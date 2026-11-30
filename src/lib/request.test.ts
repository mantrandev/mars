import { describe, expect, it } from 'vitest';
import { buildHttpRequest, keyValue, normalizeRequest, splitQuery } from './request';

const variables = [keyValue('host', 'https://api.test'), keyValue('token', 'abc'), keyValue('off', 'x', false)];

describe('normalizeRequest', () => {
  it('fills every field for an empty input', () => {
    expect(normalizeRequest(null)).toEqual({
      method: 'GET',
      url: '',
      params: [],
      headers: [],
      body: { mode: 'none', text: '', form: [] },
      auth: { mode: 'none', token: '', username: '', password: '' }
    });
  });

  it('drops unknown body and auth modes', () => {
    const request = normalizeRequest({ method: 'post', body: { mode: 'multipart' }, auth: { mode: 'oauth2' } });
    expect([request.method, request.body.mode, request.auth.mode]).toEqual(['POST', 'none', 'none']);
  });
});

describe('splitQuery', () => {
  it('moves the query string into params', () => {
    expect(splitQuery('https://a.test/x?q=hello%20world&flag&n=1+2#top')).toEqual({
      url: 'https://a.test/x#top',
      params: [keyValue('q', 'hello world'), keyValue('flag', ''), keyValue('n', '1 2')]
    });
  });
});

describe('buildHttpRequest', () => {
  it('interpolates variables and appends enabled params', () => {
    const request = buildHttpRequest(
      normalizeRequest({
        url: '{{host}}/users?page=1',
        params: [keyValue('q', 'a b'), keyValue('skip', 'x', false)],
        headers: [keyValue('X-Token', '{{token}}'), keyValue('X-Unknown', '{{missing}}{{off}}')]
      }),
      variables
    );
    expect(request.url).toBe('https://api.test/users?page=1&q=a%20b');
    expect(request.headers).toEqual([['X-Token', 'abc'], ['X-Unknown', '{{missing}}{{off}}']]);
    expect(request.body).toBeNull();
  });

  it('adds a scheme when the url has none', () => {
    expect(buildHttpRequest(normalizeRequest({ url: 'localhost:3000/a' }), []).url).toBe('http://localhost:3000/a');
  });

  it('sends a json body with a default content type', () => {
    const request = buildHttpRequest(normalizeRequest({ method: 'POST', url: 'a.test', body: { mode: 'json', text: '{"t":"{{token}}"}' } }), variables);
    expect(request.body).toBe('{"t":"abc"}');
    expect(request.headers).toEqual([['Content-Type', 'application/json']]);
  });

  it('keeps a content type the user set', () => {
    const request = buildHttpRequest(
      normalizeRequest({ url: 'a.test', headers: [keyValue('content-type', 'application/vnd.api+json')], body: { mode: 'json', text: '{}' } }),
      []
    );
    expect(request.headers).toEqual([['content-type', 'application/vnd.api+json']]);
  });

  it('encodes a form body', () => {
    const request = buildHttpRequest(
      normalizeRequest({ url: 'a.test', body: { mode: 'form', form: [keyValue('a', '1 2'), keyValue('b', 'x&y'), keyValue('c', 'z', false)] } }),
      []
    );
    expect(request.body).toBe('a=1%202&b=x%26y');
    expect(request.headers).toEqual([['Content-Type', 'application/x-www-form-urlencoded']]);
  });

  it('builds bearer and basic authorization headers', () => {
    const bearer = buildHttpRequest(normalizeRequest({ url: 'a.test', auth: { mode: 'bearer', token: '{{token}}' } }), variables);
    const basic = buildHttpRequest(normalizeRequest({ url: 'a.test', auth: { mode: 'basic', username: 'user', password: 'pässword' } }), []);
    expect(bearer.headers).toEqual([['Authorization', 'Bearer abc']]);
    expect(basic.headers).toEqual([['Authorization', 'Basic dXNlcjpww6Rzc3dvcmQ=']]);
  });
});
