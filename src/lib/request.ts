import type { AuthMode, BodyMode, HttpRequest, KeyValue, RequestData } from './types';

const BODY_MODES: BodyMode[] = ['none', 'json', 'text', 'xml', 'form'];
const AUTH_MODES: AuthMode[] = ['none', 'bearer', 'basic'];
const CONTENT_TYPES: Record<string, string> = {
  json: 'application/json',
  text: 'text/plain',
  xml: 'application/xml',
  form: 'application/x-www-form-urlencoded'
};

const text = (value: unknown) => (typeof value === 'string' ? value : value == null ? '' : String(value));

export const keyValue = (name: unknown, value: unknown, enabled = true): KeyValue => ({
  name: text(name),
  value: text(value),
  enabled
});

const keyValues = (list: unknown): KeyValue[] =>
  Array.isArray(list)
    ? list.filter((entry) => entry && typeof entry === 'object').map((entry) => keyValue(entry.name, entry.value, entry.enabled !== false))
    : [];

export const normalizeRequest = (input: unknown): RequestData => {
  const source = (input && typeof input === 'object' ? input : {}) as Record<string, any>;
  const body = source.body && typeof source.body === 'object' ? source.body : {};
  const auth = source.auth && typeof source.auth === 'object' ? source.auth : {};
  return {
    method: text(source.method).toUpperCase() || 'GET',
    url: text(source.url),
    params: keyValues(source.params),
    headers: keyValues(source.headers),
    body: {
      mode: BODY_MODES.includes(body.mode) ? body.mode : 'none',
      text: text(body.text),
      form: keyValues(body.form)
    },
    auth: {
      mode: AUTH_MODES.includes(auth.mode) ? auth.mode : 'none',
      token: text(auth.token),
      username: text(auth.username),
      password: text(auth.password)
    }
  };
};

export const splitQuery = (url: string): { url: string; params: KeyValue[] } => {
  const queryStart = url.indexOf('?');
  if (queryStart === -1) {
    return { url, params: [] };
  }
  const hashStart = url.indexOf('#', queryStart);
  const query = url.slice(queryStart + 1, hashStart === -1 ? undefined : hashStart);
  const decode = (part: string) => {
    try {
      return decodeURIComponent(part.replace(/\+/g, ' '));
    } catch {
      return part;
    }
  };
  const params = query
    .split('&')
    .filter(Boolean)
    .map((pair) => {
      const separator = pair.indexOf('=');
      return separator === -1 ? keyValue(decode(pair), '') : keyValue(decode(pair.slice(0, separator)), decode(pair.slice(separator + 1)));
    });
  return { url: url.slice(0, queryStart) + (hashStart === -1 ? '' : url.slice(hashStart)), params };
};

export const interpolate = (template: string, variables: Record<string, string>) =>
  template.replace(/\{\{\s*([^{}]+?)\s*\}\}/g, (match, name) => (name in variables ? variables[name] : match));

const base64 = (value: string) => {
  const bytes = new TextEncoder().encode(value);
  return btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(''));
};

export const buildHttpRequest = (data: RequestData, environment: KeyValue[], timeoutMs = 30000): HttpRequest => {
  const variables: Record<string, string> = {};
  for (const variable of environment) {
    if (variable.enabled && variable.name) {
      variables[variable.name] = variable.value;
    }
  }
  const resolve = (value: string) => interpolate(value, variables);
  const active = (list: KeyValue[]) => list.filter((entry) => entry.enabled && entry.name);

  let url = resolve(data.url).trim();
  if (url && !/^[a-z][a-z0-9+.-]*:\/\//i.test(url)) {
    url = `http://${url}`;
  }
  const query = active(data.params)
    .map((param) => `${encodeURIComponent(resolve(param.name))}=${encodeURIComponent(resolve(param.value))}`)
    .join('&');
  if (query) {
    url += (url.includes('?') ? '&' : '?') + query;
  }

  const headers: [string, string][] = active(data.headers).map((header) => [resolve(header.name), resolve(header.value)]);
  const hasHeader = (name: string) => headers.some(([existing]) => existing.toLowerCase() === name);

  if (!hasHeader('authorization')) {
    if (data.auth.mode === 'bearer') {
      headers.push(['Authorization', `Bearer ${resolve(data.auth.token)}`]);
    }
    if (data.auth.mode === 'basic') {
      headers.push(['Authorization', `Basic ${base64(`${resolve(data.auth.username)}:${resolve(data.auth.password)}`)}`]);
    }
  }

  let body: string | null = null;
  if (data.body.mode === 'form') {
    body = active(data.body.form)
      .map((field) => `${encodeURIComponent(resolve(field.name))}=${encodeURIComponent(resolve(field.value))}`)
      .join('&');
  } else if (data.body.mode !== 'none') {
    body = resolve(data.body.text);
  }
  if (body !== null && !hasHeader('content-type')) {
    headers.push(['Content-Type', CONTENT_TYPES[data.body.mode]]);
  }

  return { method: data.method, url, headers, body, timeoutMs };
};
