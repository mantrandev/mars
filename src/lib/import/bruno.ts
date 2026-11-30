import { parse as parseYaml } from 'yaml';
import { keyValue, normalizeRequest, splitQuery } from '../request';
import type { EnvironmentInput, ImportPayload, KeyValue, RequestData, TextFile, TreeNode } from '../types';

const HTTP_METHODS = ['get', 'post', 'put', 'patch', 'delete', 'options', 'head', 'connect', 'trace'];
const ROOT_FILES = ['bruno.json', 'opencollection.yml', 'collection.bru'];
const FOLDER_FILES = ['folder.bru', 'folder.yml'];
const BODY_MODES: Record<string, RequestData['body']['mode']> = {
  json: 'json',
  text: 'text',
  xml: 'xml',
  formUrlEncoded: 'form',
  'form-urlencoded': 'form',
  graphql: 'json'
};

type Blocks = Record<string, string[]>;

export const parseBruBlocks = (content: string): Blocks => {
  const blocks: Blocks = {};
  let current: string[] | null = null;
  let closing = '}';
  for (const line of content.split(/\r\n|\r|\n/)) {
    if (current) {
      if (line === closing) {
        current = null;
      } else {
        current.push(line.startsWith('  ') ? line.slice(2) : line);
      }
      continue;
    }
    const opening = line.match(/^([A-Za-z][\w:-]*)\s*([{[])\s*$/);
    if (opening) {
      current = blocks[opening[1]] = [];
      closing = opening[2] === '{' ? '}' : ']';
    }
  }
  return blocks;
};

const dictionary = (lines: string[] = []): KeyValue[] =>
  lines
    .filter((line) => line.trim())
    .map((line) => {
      const trimmed = line.trim();
      const disabled = trimmed.startsWith('~');
      const entry = disabled ? trimmed.slice(1) : trimmed;
      const separator = entry.indexOf(':');
      return separator === -1
        ? keyValue(entry, '', !disabled)
        : keyValue(entry.slice(0, separator).trim(), entry.slice(separator + 1).trim(), !disabled);
    });

const lookup = (entries: KeyValue[], name: string) => entries.find((entry) => entry.name === name)?.value || '';

type Parsed = { name: string; seq: number; request: RequestData | null };

const withParams = (url: string, listed: KeyValue[]) => {
  const split = splitQuery(url);
  return { url: split.url, params: listed.length ? listed : split.params };
};

const parseBruFile = (content: string, fallbackName: string): Parsed => {
  const blocks = parseBruBlocks(content);
  const meta = dictionary(blocks.meta);
  const methodBlock = HTTP_METHODS.find((method) => blocks[method]) || (blocks.http ? 'http' : null);
  const name = lookup(meta, 'name') || fallbackName;
  const seq = Number(lookup(meta, 'seq')) || 0;
  if (!methodBlock) {
    return { name, seq, request: null };
  }

  const definition = dictionary(blocks[methodBlock]);
  const method = methodBlock === 'http' ? lookup(definition, 'method') : methodBlock;
  const bodyMode = BODY_MODES[lookup(definition, 'body')] || 'none';
  const authMode = lookup(definition, 'auth');

  const body: Partial<RequestData['body']> = { mode: bodyMode };
  if (lookup(definition, 'body') === 'graphql') {
    body.text = JSON.stringify(
      { query: (blocks['body:graphql'] || []).join('\n'), variables: (blocks['body:graphql:vars'] || []).join('\n') },
      null,
      2
    );
  } else if (bodyMode === 'form') {
    body.form = dictionary(blocks['body:form-urlencoded']);
  } else if (bodyMode !== 'none') {
    body.text = (blocks[`body:${bodyMode}`] || blocks.body || []).join('\n');
  }

  const auth: Partial<RequestData['auth']> = { mode: 'none' };
  if (authMode === 'bearer') {
    Object.assign(auth, { mode: 'bearer', token: lookup(dictionary(blocks['auth:bearer']), 'token') });
  } else if (authMode === 'basic') {
    const basic = dictionary(blocks['auth:basic']);
    Object.assign(auth, { mode: 'basic', username: lookup(basic, 'username'), password: lookup(basic, 'password') });
  }

  const listedParams = dictionary(blocks['params:query'] || blocks.query);
  return {
    name,
    seq,
    request: normalizeRequest({
      method,
      ...withParams(lookup(definition, 'url'), listedParams),
      headers: dictionary(blocks.headers),
      body,
      auth
    })
  };
};

const yamlPairs = (list: unknown): KeyValue[] =>
  Array.isArray(list)
    ? list
        .filter((entry) => entry && typeof entry === 'object')
        .map((entry) => keyValue(entry.name, typeof entry.value === 'object' ? '' : entry.value, entry.disabled !== true))
    : [];

const parseYamlFile = (content: string, fallbackName: string): Parsed => {
  const document = parseYaml(content) || {};
  const name = String(document.info?.name || fallbackName);
  const seq = Number(document.info?.seq) || 0;
  const http = document.http;
  if (!http || typeof http !== 'object') {
    return { name, seq, request: null };
  }

  const body: Partial<RequestData['body']> = { mode: 'none' };
  const sourceBody = http.body;
  if (sourceBody && typeof sourceBody === 'object') {
    const mode = BODY_MODES[sourceBody.type] || 'none';
    body.mode = mode;
    if (mode === 'form') {
      body.form = yamlPairs(sourceBody.data);
    } else if (mode !== 'none') {
      body.text = typeof sourceBody.data === 'string' ? sourceBody.data : '';
    }
  }

  const auth: Partial<RequestData['auth']> = { mode: 'none' };
  if (http.auth?.type === 'bearer') {
    Object.assign(auth, { mode: 'bearer', token: http.auth.token });
  } else if (http.auth?.type === 'basic') {
    Object.assign(auth, { mode: 'basic', username: http.auth.username, password: http.auth.password });
  }

  const queryParams = Array.isArray(http.params) ? http.params.filter((param: any) => param?.type !== 'path') : [];
  return {
    name,
    seq,
    request: normalizeRequest({
      method: http.method,
      ...withParams(String(http.url || ''), yamlPairs(queryParams)),
      headers: yamlPairs(http.headers),
      body,
      auth
    })
  };
};

const parseEnvironment = (file: TextFile, name: string): EnvironmentInput => {
  if (file.path.endsWith('.bru')) {
    return { name, variables: dictionary(parseBruBlocks(file.content).vars) };
  }
  const document = parseYaml(file.content) || {};
  return { name: String(document.name || name), variables: yamlPairs(document.variables) };
};

type Folder = { name: string; seq: number; folders: Map<string, Folder>; requests: Parsed[] };

const newFolder = (name: string): Folder => ({ name, seq: 0, folders: new Map(), requests: [] });

const toNodes = (folder: Folder): TreeNode[] => {
  const entries = [
    ...[...folder.folders.values()].map((child) => ({
      seq: child.seq,
      node: { kind: 'folder', name: child.name, items: toNodes(child) } as TreeNode
    })),
    ...folder.requests.map((request) => ({
      seq: request.seq,
      node: { kind: 'request', name: request.name, request: request.request } as TreeNode
    }))
  ];
  return entries.sort((left, right) => left.seq - right.seq).map((entry) => entry.node);
};

const baseName = (fileName: string) => fileName.replace(/\.(bru|ya?ml)$/, '');

export const isBrunoCollection = (files: TextFile[]) => files.some((file) => ['bruno.json', 'opencollection.yml'].includes(file.path));

export const parseBruno = (files: TextFile[], directoryName: string): ImportPayload => {
  if (!isBrunoCollection(files)) {
    throw new Error('No bruno.json or opencollection.yml found in this folder');
  }

  let collectionName = directoryName;
  const root = newFolder(directoryName);
  const environments: EnvironmentInput[] = [];

  for (const file of files) {
    const segments = file.path.split('/');
    const fileName = segments[segments.length - 1];

    if (file.path === 'bruno.json') {
      collectionName = JSON.parse(file.content).name || collectionName;
      continue;
    }
    if (file.path === 'opencollection.yml') {
      collectionName = parseYaml(file.content)?.info?.name || collectionName;
      continue;
    }
    if (ROOT_FILES.includes(file.path) || fileName.endsWith('.json')) {
      continue;
    }
    if (segments[0] === 'environments' && segments.length === 2) {
      environments.push(parseEnvironment(file, baseName(fileName)));
      continue;
    }

    let folder = root;
    for (const segment of segments.slice(0, -1)) {
      if (!folder.folders.has(segment)) {
        folder.folders.set(segment, newFolder(segment));
      }
      folder = folder.folders.get(segment)!;
    }

    const parsed = fileName.endsWith('.bru') ? parseBruFile(file.content, baseName(fileName)) : parseYamlFile(file.content, baseName(fileName));
    if (FOLDER_FILES.includes(fileName)) {
      folder.name = parsed.name === 'folder' ? folder.name : parsed.name;
      folder.seq = parsed.seq;
    } else if (parsed.request) {
      folder.requests.push(parsed);
    }
  }

  return { collections: [{ name: String(collectionName), items: toNodes(root) }], environments };
};
