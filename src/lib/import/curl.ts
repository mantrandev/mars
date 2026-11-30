import { keyValue, normalizeRequest, splitQuery } from '../request';
import type { KeyValue, RequestData, TreeNode } from '../types';

const FLAGS_WITH_VALUE = new Set([
  '-A', '--user-agent', '-b', '--cookie', '-c', '--cookie-jar', '-e', '--referer', '-o', '--output', '-m', '--max-time',
  '--connect-timeout', '-x', '--proxy', '--cacert', '--cert', '--key', '-w', '--write-out', '--retry', '-F', '--form'
]);

export const tokenize = (command: string): string[] => {
  const tokens: string[] = [];
  let current = '';
  let started = false;
  let quote: string | null = null;
  const source = command.replace(/\\\r?\n/g, ' ');

  for (let index = 0; index < source.length; index++) {
    const char = source[index];
    if (quote) {
      if (char === quote) {
        quote = null;
      } else if (char === '\\' && quote === '"' && index + 1 < source.length) {
        current += source[++index];
      } else {
        current += char;
      }
    } else if (char === '"' || char === "'") {
      quote = char;
      started = true;
    } else if (char === '\\' && index + 1 < source.length) {
      current += source[++index];
      started = true;
    } else if (/\s/.test(char)) {
      if (started) {
        tokens.push(current);
        current = '';
        started = false;
      }
    } else {
      current += char;
      started = true;
    }
  }
  if (started) {
    tokens.push(current);
  }
  return tokens;
};

const isJson = (value: string) => {
  try {
    JSON.parse(value);
    return true;
  } catch {
    return false;
  }
};

export const parseCurl = (command: string): TreeNode => {
  const tokens = tokenize(command.trim());
  if (tokens[0] !== 'curl') {
    throw new Error('Command must start with "curl"');
  }

  let method = '';
  let url = '';
  let forceQuery = false;
  let jsonFlag = false;
  const headers: KeyValue[] = [];
  const data: string[] = [];
  const auth: Partial<RequestData['auth']> = { mode: 'none' };

  for (let index = 1; index < tokens.length; index++) {
    const token = tokens[index];
    const next = () => tokens[++index] ?? '';
    if (token === '-X' || token === '--request') {
      method = next().toUpperCase();
    } else if (token === '-H' || token === '--header') {
      const header = next();
      const separator = header.indexOf(':');
      if (separator > 0) {
        headers.push(keyValue(header.slice(0, separator).trim(), header.slice(separator + 1).trim()));
      }
    } else if (['-d', '--data', '--data-raw', '--data-binary', '--data-ascii', '--data-urlencode'].includes(token)) {
      data.push(next());
    } else if (token === '--json') {
      data.push(next());
      jsonFlag = true;
    } else if (token === '-u' || token === '--user') {
      const [username, ...password] = next().split(':');
      Object.assign(auth, { mode: 'basic', username, password: password.join(':') });
    } else if (token === '--url') {
      url = next();
    } else if (token === '-G' || token === '--get') {
      forceQuery = true;
    } else if (token === '-I' || token === '--head') {
      method = method || 'HEAD';
    } else if (FLAGS_WITH_VALUE.has(token)) {
      next();
    } else if (!token.startsWith('-') && !url) {
      url = token;
    }
  }
  if (!url) {
    throw new Error('No URL found in the curl command');
  }

  const split = splitQuery(url);
  const params = split.params;
  const body: Partial<RequestData['body']> = { mode: 'none' };
  const payload = data.join('&');
  const contentType = headers.find((header) => header.name.toLowerCase() === 'content-type')?.value.toLowerCase() || '';

  if (data.length && forceQuery) {
    params.push(...splitQuery(`?${payload}`).params);
  } else if (data.length) {
    if (jsonFlag || contentType.includes('json') || (!contentType && isJson(payload))) {
      body.mode = 'json';
      body.text = payload;
    } else if (contentType.includes('xml')) {
      body.mode = 'xml';
      body.text = payload;
    } else if (!contentType || contentType.includes('x-www-form-urlencoded')) {
      body.mode = 'form';
      body.form = splitQuery(`?${payload}`).params;
    } else {
      body.mode = 'text';
      body.text = payload;
    }
  }

  const resolvedMethod = method || (data.length && !forceQuery ? 'POST' : 'GET');
  const path = split.url.replace(/^[a-z][a-z0-9+.-]*:\/\/[^/]+/i, '') || '/';
  return {
    kind: 'request',
    name: `${resolvedMethod} ${path}`,
    request: normalizeRequest({ method: resolvedMethod, url: split.url, params, headers, body, auth })
  };
};
