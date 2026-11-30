import type { KeyValue } from '../lib/types';

type Props = { rows: KeyValue[]; onChange: (rows: KeyValue[]) => void; namePlaceholder?: string };

export function KeyValueTable({ rows, onChange, namePlaceholder = 'name' }: Props) {
  const edit = (index: number, patch: Partial<KeyValue>) => {
    const next = rows.slice();
    next[index] = { ...(rows[index] ?? { name: '', value: '', enabled: true }), ...patch };
    onChange(next);
  };

  return (
    <div className="kv">
      {[...rows, null].map((row, index) => (
        <div className="kv-row" key={index}>
          <input
            type="checkbox"
            checked={row ? row.enabled : true}
            disabled={!row}
            onChange={(event) => edit(index, { enabled: event.target.checked })}
          />
          <input
            className="field"
            placeholder={namePlaceholder}
            spellCheck={false}
            value={row ? row.name : ''}
            onChange={(event) => edit(index, { name: event.target.value })}
          />
          <input
            className="field"
            placeholder="value"
            spellCheck={false}
            value={row ? row.value : ''}
            onChange={(event) => edit(index, { value: event.target.value })}
          />
          <button
            className="ghost"
            disabled={!row}
            aria-label="Remove row"
            onClick={() => onChange(rows.filter((_, position) => position !== index))}
          >×</button>
        </div>
      ))}
    </div>
  );
}
