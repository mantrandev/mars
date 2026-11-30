import { describe, expect, it } from 'vitest';
import { keyValue } from '../request';
import { parseBruno, parseCurl, parseJsonFile, stringifyMars } from './index';
import { tokenize } from './curl';

describe('mars format', () => {
  it('round-trips an export', () => {
    const payload = parseJsonFile(
      JSON.stringify({
        mars: 1,
        collections: [{ name: 'A', items: [{ kind: 'folder', name: 'F', items: [{ kind: 'request', name: 'R', request: { method: 'put', url: 'x' } }] }] }],
        environments: [{ name: 'Local', variables: [{ name: 'host', value: 'h' }] }]
      })
    );
    expect(parseJsonFile(stringifyMars(payload.collections, payload.environments))).toEqual(payload);
    expect(payload.collections[0].items[0].items![0].request!.method).toBe('PUT');
    expect(payload.environments[0].variables).toEqual([keyValue('host', 'h')]);
  });

  it('rejects unknown json', () => {
    expect(() => parseJsonFile('{"hello":1}')).toThrow('Not a Mars export file');
    expect(() => parseJsonFile('nope')).toThrow('File is not valid JSON');
  });
});

describe('postman import', () => {
  const collection = {
    info: { name: 'Shop', schema: 'https://schema.getpostman.com/json/collection/v2.1.0/collection.json' },
    variable: [{ key: 'host', value: 'https://shop.test' }],
    item: [
      {
        name: 'Orders',
        item: [
          {
            name: 'Create order',
            request: {
              method: 'POST',
              header: [{ key: 'X-A', value: '1' }, { key: 'X-B', value: '2', disabled: true }],
              url: { raw: '{{host}}/orders?dry=true', query: [{ key: 'dry', value: 'true' }] },
              body: { mode: 'raw', raw: '{"id":1}', options: { raw: { language: 'json' } } },
              auth: { type: 'bearer', bearer: [{ key: 'token', value: 'tok' }] }
            }
          }
        ]
      },
      { name: 'Ping', request: 'https://shop.test/ping?x=1' },
      {
        name: 'Login',
        request: {
          method: 'POST',
          url: 'https://shop.test/login',
          body: { mode: 'urlencoded', urlencoded: [{ key: 'user', value: 'a' }] },
          auth: { type: 'basic', basic: [{ key: 'username', value: 'u' }, { key: 'password', value: 'p' }] }
        }
      }
    ]
  };

  it('maps folders, requests, auth, bodies and variables', () => {
    const payload = parseJsonFile(JSON.stringify(collection));
    const [orders, ping, login] = payload.collections[0].items;
    const create = orders.items![0].request!;

    expect(payload.collections[0].name).toBe('Shop');
    expect(payload.environments).toEqual([{ name: 'Shop variables', variables: [keyValue('host', 'https://shop.test')] }]);
    expect(create.url).toBe('{{host}}/orders');
    expect(create.params).toEqual([keyValue('dry', 'true')]);
    expect(create.headers).toEqual([keyValue('X-A', '1'), keyValue('X-B', '2', false)]);
    expect(create.body).toEqual({ mode: 'json', text: '{"id":1}', form: [] });
    expect(create.auth).toMatchObject({ mode: 'bearer', token: 'tok' });
    expect(ping.request).toMatchObject({ method: 'GET', url: 'https://shop.test/ping', params: [keyValue('x', '1')] });
    expect(login.request!.body).toEqual({ mode: 'form', text: '', form: [keyValue('user', 'a')] });
    expect(login.request!.auth).toMatchObject({ mode: 'basic', username: 'u', password: 'p' });
  });
});

describe('curl import', () => {
  it('tokenizes quotes and line continuations', () => {
    expect(tokenize(`curl -H 'A: b c' \\\n  "x \\"y\\"" plain\\ text ''`)).toEqual(['curl', '-H', 'A: b c', 'x "y"', 'plain text', '']);
  });

  it('parses a json post', () => {
    const node = parseCurl(`curl -X POST 'https://a.test/users?debug=1' \\\n -H 'Content-Type: application/json' -H "X-Id: 7" --data-raw '{"name":"a"}' --compressed -u me:se:cret`);
    expect(node.name).toBe('POST /users');
    expect(node.request).toMatchObject({
      method: 'POST',
      url: 'https://a.test/users',
      params: [keyValue('debug', '1')],
      headers: [keyValue('Content-Type', 'application/json'), keyValue('X-Id', '7')],
      body: { mode: 'json', text: '{"name":"a"}' },
      auth: { mode: 'basic', username: 'me', password: 'se:cret' }
    });
  });

  it('defaults to POST with a form body when data has no content type', () => {
    const node = parseCurl('curl https://a.test/login -d user=a -d pass=b%20c');
    expect(node.request).toMatchObject({ method: 'POST', body: { mode: 'form', form: [keyValue('user', 'a'), keyValue('pass', 'b c')] } });
  });

  it('moves data into the query with -G and skips flags that take a value', () => {
    const node = parseCurl('curl -G -o out.txt https://a.test/search -d q=mars');
    expect(node.request).toMatchObject({ method: 'GET', url: 'https://a.test/search', params: [keyValue('q', 'mars')], body: { mode: 'none' } });
  });

  it('rejects text that is not a curl command', () => {
    expect(() => parseCurl('wget https://a.test')).toThrow('Command must start with "curl"');
    expect(() => parseCurl('curl -X GET')).toThrow('No URL found in the curl command');
  });
});

describe('bruno import', () => {
  const bruRequest = [
    'meta {',
    '  name: echo json',
    '  type: http',
    '  seq: 2',
    '}',
    '',
    'post {',
    '  url: {{host}}/api/echo/json?trace=1',
    '  body: json',
    '  auth: bearer',
    '}',
    '',
    'params:query {',
    '  trace: 1',
    '  ~debug: true',
    '}',
    '',
    'headers {',
    '  foo: bar',
    '  ~x-off: a:b',
    '}',
    '',
    'auth:bearer {',
    '  token: {{token}}',
    '}',
    '',
    'body:json {',
    '  {',
    '    "hello": {',
    '      "to": "bruno"',
    '    }',
    '  }',
    '}',
    '',
    'tests {',
    '  test("x", function() {',
    '  });',
    '}',
    ''
  ].join('\r\n');

  const files = [
    { path: 'bruno.json', content: '{"version":"1","name":"testbench","type":"collection"}' },
    { path: 'collection.bru', content: 'headers {\n  a: b\n}\n' },
    { path: 'echo/echo json.bru', content: bruRequest },
    { path: 'echo/folder.bru', content: 'meta {\n  name: Echo Folder\n  seq: 1\n}\n' },
    { path: 'echo/first.bru', content: 'meta {\n  name: first\n  seq: 1\n}\n\nget {\n  url: https://a.test/first\n  body: none\n  auth: none\n}\n' },
    { path: 'echo/form.bru', content: 'meta {\n  name: form\n  seq: 3\n}\n\npost {\n  url: https://a.test/form\n  body: formUrlEncoded\n  auth: basic\n}\n\nauth:basic {\n  username: u\n  password: p\n}\n\nbody:form-urlencoded {\n  k: v\n}\n' },
    { path: 'echo/script.bru', content: 'meta {\n  name: script only\n}\n' },
    { path: 'environments/Local.bru', content: 'vars {\n  host: http://localhost:8081\n  ~off: 1\n}\nvars:secret [\n  apiKey\n]\n' },
    { path: 'package.json', content: '{}' }
  ];

  it('builds the tree from .bru files', () => {
    const payload = parseBruno(files, 'collection-dir');
    const [folder] = payload.collections[0].items;

    expect(payload.collections[0].name).toBe('testbench');
    expect(payload.collections[0].items).toHaveLength(1);
    expect(folder.name).toBe('Echo Folder');
    expect(folder.items!.map((item) => item.name)).toEqual(['first', 'echo json', 'form']);
    expect(folder.items![1].request).toEqual({
      method: 'POST',
      url: '{{host}}/api/echo/json',
      params: [keyValue('trace', '1'), keyValue('debug', 'true', false)],
      headers: [keyValue('foo', 'bar'), keyValue('x-off', 'a:b', false)],
      body: { mode: 'json', text: '{\n  "hello": {\n    "to": "bruno"\n  }\n}', form: [] },
      auth: { mode: 'bearer', token: '{{token}}', username: '', password: '' }
    });
    expect(folder.items![2].request).toMatchObject({
      body: { mode: 'form', form: [keyValue('k', 'v')] },
      auth: { mode: 'basic', username: 'u', password: 'p' }
    });
    expect(payload.environments).toEqual([
      { name: 'Local', variables: [keyValue('host', 'http://localhost:8081'), keyValue('off', '1', false)] }
    ]);
  });

  it('builds the tree from opencollection yml files', () => {
    const payload = parseBruno(
      [
        { path: 'opencollection.yml', content: "opencollection: '1.0.0'\n\ninfo:\n  name: yml-bench\n" },
        { path: 'admin/folder.yml', content: 'info:\n  name: Admin\n  type: folder\n  seq: 1\n' },
        {
          path: 'admin/body.yml',
          content: [
            'info:',
            '  name: body',
            '  type: http',
            '  seq: 5',
            '',
            'http:',
            '  method: POST',
            '  url: "{{base}}/api?x=1"',
            '  headers:',
            '    - name: Content-Type',
            '      value: application/json',
            '    - name: X-Off',
            '      value: off',
            '      disabled: true',
            '  body:',
            '    type: json',
            '    data: |-',
            '      {"hello":"world"}',
            '  auth:',
            '    type: basic',
            '    username: bruno',
            '    password: della',
            ''
          ].join('\n')
        },
        { path: 'inherit.yml', content: 'info:\n  name: inherit\n  type: http\n\nhttp:\n  method: GET\n  url: localhost:4000/posts\n  auth: inherit\n' },
        { path: 'environments/Local.yml', content: 'name: Local\n\nvariables:\n  - name: localhost\n    value: http://localhost:8081\n' }
      ],
      'dir'
    );
    const [inherit, admin] = payload.collections[0].items;

    expect(payload.collections[0].name).toBe('yml-bench');
    expect(inherit.request).toMatchObject({ method: 'GET', url: 'localhost:4000/posts', auth: { mode: 'none' } });
    expect(admin.name).toBe('Admin');
    expect(admin.items![0].request).toEqual({
      method: 'POST',
      url: '{{base}}/api',
      params: [keyValue('x', '1')],
      headers: [keyValue('Content-Type', 'application/json'), keyValue('X-Off', 'off', false)],
      body: { mode: 'json', text: '{"hello":"world"}', form: [] },
      auth: { mode: 'basic', token: '', username: 'bruno', password: 'della' }
    });
    expect(payload.environments).toEqual([{ name: 'Local', variables: [keyValue('localhost', 'http://localhost:8081')] }]);
  });

  it('rejects a folder that is not a bruno collection', () => {
    expect(() => parseBruno([{ path: 'a.bru', content: '' }], 'dir')).toThrow('No bruno.json or opencollection.yml found');
  });
});
