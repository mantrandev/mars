import { useMemo, useState } from 'react';
import type { HttpResponse } from '../lib/types';

export type ResponseState = { loading: boolean; response?: HttpResponse; error?: string };

const formatSize = (bytes: number) => (bytes < 1024 ? `${bytes} B` : bytes < 1048576 ? `${(bytes / 1024).toFixed(1)} KB` : `${(bytes / 1048576).toFixed(2)} MB`);

const pretty = (body: string) => {
  try {
    return JSON.stringify(JSON.parse(body), null, 2);
  } catch {
    return body;
  }
};

export function ResponseView({ state }: { state?: ResponseState }) {
  const [tab, setTab] = useState<'Body' | 'Headers'>('Body');
  const response = state?.response;
  const body = useMemo(() => (response ? pretty(response.body) : ''), [response]);

  if (!state) {
    return <section className="response empty">Send the request to see a response. <b>⌘ Enter</b></section>;
  }
  if (state.loading) {
    return <section className="response empty">Sending…</section>;
  }
  if (state.error || !response) {
    return (
      <section className="response">
        <div className="flag hot">Request failed</div>
        <pre className="output">{state.error}</pre>
      </section>
    );
  }

  const tone = response.status < 300 ? 'ok' : response.status < 400 ? 'info' : response.status < 500 ? 'warn' : 'hot';
  return (
    <section className="response">
      <div className="meta">
        <span className={`status ${tone}`}>{response.status} {response.statusText}</span>
        <span><b>TIME</b> {response.durationMs} ms</span>
        <span><b>SIZE</b> {formatSize(response.size)}</span>
        <span className="spacer" />
        {(['Body', 'Headers'] as const).map((name) => (
          <button key={name} className={name === tab ? 'tab active' : 'tab'} onClick={() => setTab(name)}>
            {name}
            {name === 'Headers' ? <span className="n">{response.headers.length}</span> : null}
          </button>
        ))}
      </div>
      {tab === 'Body' ? (
        <pre className="output">{body || <span className="muted">Empty body</span>}</pre>
      ) : (
        <div className="output headers">
          {response.headers.map(([name, value], index) => (
            <div key={index}><b>{name}</b> {value}</div>
          ))}
        </div>
      )}
    </section>
  );
}
