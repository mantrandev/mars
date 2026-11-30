import { useState } from 'react';
import type { AuthMode, BodyMode, Item, RequestData } from '../lib/types';
import { KeyValueTable } from './KeyValueTable';

const METHODS = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'];
const BODY_MODES: { value: BodyMode; label: string }[] = [
  { value: 'none', label: 'No body' },
  { value: 'json', label: 'JSON' },
  { value: 'text', label: 'Text' },
  { value: 'xml', label: 'XML' },
  { value: 'form', label: 'Form URL encoded' }
];
const AUTH_MODES: { value: AuthMode; label: string }[] = [
  { value: 'none', label: 'No auth' },
  { value: 'bearer', label: 'Bearer token' },
  { value: 'basic', label: 'Basic auth' }
];
const TABS = ['Params', 'Headers', 'Body', 'Auth'] as const;

type Props = { item: Item; data: RequestData; sending: boolean; onChange: (data: RequestData) => void; onSend: () => void };

export function RequestEditor({ item, data, sending, onChange, onSend }: Props) {
  const [tab, setTab] = useState<(typeof TABS)[number]>('Params');
  const patch = (change: Partial<RequestData>) => onChange({ ...data, ...change });
  const counts: Record<string, number> = {
    Params: data.params.filter((row) => row.enabled && row.name).length,
    Headers: data.headers.filter((row) => row.enabled && row.name).length,
    Body: data.body.mode === 'none' ? 0 : 1,
    Auth: data.auth.mode === 'none' ? 0 : 1
  };

  return (
    <section
      className="editor"
      onKeyDown={(event) => {
        if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
          onSend();
        }
      }}
    >
      <div className="k">{item.name}</div>
      <div className="url-bar">
        <select className={`method m-${data.method}`} value={data.method} onChange={(event) => patch({ method: event.target.value })}>
          {(METHODS.includes(data.method) ? METHODS : [data.method, ...METHODS]).map((method) => (
            <option key={method}>{method}</option>
          ))}
        </select>
        <input
          className="field url"
          placeholder="https://api.example.com/users or {{host}}/users"
          spellCheck={false}
          value={data.url}
          onChange={(event) => patch({ url: event.target.value })}
          onKeyDown={(event) => event.key === 'Enter' && onSend()}
        />
        <button className="primary" disabled={sending || !data.url.trim()} onClick={onSend}>
          {sending ? 'Sending…' : 'Send'}
        </button>
      </div>

      <div className="tabs">
        {TABS.map((name) => (
          <button key={name} className={name === tab ? 'tab active' : 'tab'} onClick={() => setTab(name)}>
            {name}
            {counts[name] ? <span className="n">{counts[name]}</span> : null}
          </button>
        ))}
      </div>

      <div className="tab-body">
        {tab === 'Params' ? <KeyValueTable rows={data.params} onChange={(params) => patch({ params })} /> : null}
        {tab === 'Headers' ? <KeyValueTable rows={data.headers} onChange={(headers) => patch({ headers })} namePlaceholder="header" /> : null}
        {tab === 'Body' ? (
          <>
            <select className="field narrow" value={data.body.mode} onChange={(event) => patch({ body: { ...data.body, mode: event.target.value as BodyMode } })}>
              {BODY_MODES.map((mode) => <option key={mode.value} value={mode.value}>{mode.label}</option>)}
            </select>
            {data.body.mode === 'form' ? (
              <KeyValueTable rows={data.body.form} onChange={(form) => patch({ body: { ...data.body, form } })} />
            ) : data.body.mode !== 'none' ? (
              <textarea
                className="field code"
                spellCheck={false}
                value={data.body.text}
                onChange={(event) => patch({ body: { ...data.body, text: event.target.value } })}
              />
            ) : null}
          </>
        ) : null}
        {tab === 'Auth' ? (
          <>
            <select className="field narrow" value={data.auth.mode} onChange={(event) => patch({ auth: { ...data.auth, mode: event.target.value as AuthMode } })}>
              {AUTH_MODES.map((mode) => <option key={mode.value} value={mode.value}>{mode.label}</option>)}
            </select>
            {data.auth.mode === 'bearer' ? (
              <input className="field" placeholder="token" spellCheck={false} value={data.auth.token} onChange={(event) => patch({ auth: { ...data.auth, token: event.target.value } })} />
            ) : null}
            {data.auth.mode === 'basic' ? (
              <div className="pair">
                <input className="field" placeholder="username" spellCheck={false} value={data.auth.username} onChange={(event) => patch({ auth: { ...data.auth, username: event.target.value } })} />
                <input className="field" placeholder="password" type="password" value={data.auth.password} onChange={(event) => patch({ auth: { ...data.auth, password: event.target.value } })} />
              </div>
            ) : null}
          </>
        ) : null}
      </div>
    </section>
  );
}
