import { keyValue, normalizeRequest, splitQuery } from '../request';
import type { ImportPayload, KeyValue, RequestData, TreeNode } from '../types';

const pairs = (list: unknown): KeyValue[] =>
  Array.isArray(list)
    ? list.filter((entry) => entry && entry.key != null).map((entry) => keyValue(entry.key, entry.value, entry.disabled !== true))
    : [];

const authField = (list: unknown, key: string) => {
  const entry = Array.isArray(list) ? list.find((field) => field && field.key === key) : null;
  return entry ? entry.value : '';
};

const toRequest = (request: any): RequestData => {
  const source = typeof request === 'string' ? { url: request } : request || {};
  const rawUrl = typeof source.url === 'string' ? source.url : source.url?.raw || '';
  const split = splitQuery(rawUrl);
  const listedParams = typeof source.url === 'object' ? pairs(source.url?.query) : [];

  const body: Partial<RequestData['body']> = { mode: 'none' };
  if (source.body?.mode === 'raw') {
    const language = source.body.options?.raw?.language;
    body.mode = language === 'json' ? 'json' : language === 'xml' ? 'xml' : 'text';
    body.text = source.body.raw || '';
  } else if (source.body?.mode === 'urlencoded') {
    body.mode = 'form';
    body.form = pairs(source.body.urlencoded);
  } else if (source.body?.mode === 'graphql') {
    body.mode = 'json';
    body.text = JSON.stringify({ query: source.body.graphql?.query || '', variables: source.body.graphql?.variables || '' }, null, 2);
  }

  const auth: Partial<RequestData['auth']> = { mode: 'none' };
  if (source.auth?.type === 'bearer') {
    auth.mode = 'bearer';
    auth.token = authField(source.auth.bearer, 'token');
  } else if (source.auth?.type === 'basic') {
    auth.mode = 'basic';
    auth.username = authField(source.auth.basic, 'username');
    auth.password = authField(source.auth.basic, 'password');
  }

  return normalizeRequest({
    method: source.method || 'GET',
    url: split.url,
    params: listedParams.length ? listedParams : split.params,
    headers: pairs(source.header),
    body,
    auth
  });
};

const toNodes = (items: unknown): TreeNode[] =>
  Array.isArray(items)
    ? items
        .filter((item) => item && typeof item === 'object')
        .map((item) =>
          Array.isArray(item.item)
            ? { kind: 'folder', name: String(item.name || 'Folder'), items: toNodes(item.item) }
            : { kind: 'request', name: String(item.name || 'Request'), request: toRequest(item.request) }
        )
    : [];

export const isPostman = (file: any) => Boolean(file?.info?.schema && String(file.info.schema).includes('getpostman.com'));

export const parsePostman = (file: any): ImportPayload => {
  if (!isPostman(file)) {
    throw new Error('Not a Postman collection');
  }
  const name = String(file.info.name || 'Postman Collection');
  const variables = pairs(file.variable);
  return {
    collections: [{ name, items: toNodes(file.item) }],
    environments: variables.length ? [{ name: `${name} variables`, variables }] : []
  };
};
