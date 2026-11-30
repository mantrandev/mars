import { useState } from 'react';
import type { Environment, KeyValue } from '../lib/types';
import { KeyValueTable } from './KeyValueTable';
import { Modal } from './Modal';

type Draft = { id: number | null; name: string; variables: KeyValue[] };

type Props = {
  environments: Environment[];
  onSave: (draft: Draft) => Promise<Environment | undefined>;
  onDelete: (id: number) => Promise<void>;
  onClose: () => void;
};

const blank = (): Draft => ({ id: null, name: 'New environment', variables: [] });

export function EnvironmentModal({ environments, onSave, onDelete, onClose }: Props) {
  const [draft, setDraft] = useState<Draft>(() => (environments[0] ? { ...environments[0] } : blank()));

  const save = async () => {
    const saved = await onSave({ ...draft, variables: draft.variables.filter((variable) => variable.name) });
    if (saved) {
      setDraft({ ...saved });
    }
  };

  const remove = async () => {
    if (draft.id !== null) {
      await onDelete(draft.id);
    }
    const rest = environments.filter((environment) => environment.id !== draft.id);
    setDraft(rest[0] ? { ...rest[0] } : blank());
  };

  return (
    <Modal
      title="Environments"
      wide
      onClose={onClose}
      footer={<>
        {draft.id !== null ? <button className="danger" onClick={remove}>Delete</button> : null}
        <span className="spacer" />
        <button onClick={onClose}>Close</button>
        <button className="primary" disabled={!draft.name.trim()} onClick={save}>Save</button>
      </>}
    >
      <div className="env">
        <div className="env-list">
          {environments.map((environment) => (
            <button
              key={environment.id}
              className={environment.id === draft.id ? 'menu-item active' : 'menu-item'}
              onClick={() => setDraft({ ...environment })}
            >{environment.name}</button>
          ))}
          <button className="menu-item" onClick={() => setDraft(blank())}>＋ New</button>
        </div>
        <div className="env-edit">
          <input className="field" spellCheck={false} value={draft.name} onChange={(event) => setDraft({ ...draft, name: event.target.value })} />
          <p className="muted">Use a variable anywhere in a request as {'{{name}}'}.</p>
          <KeyValueTable rows={draft.variables} onChange={(variables) => setDraft({ ...draft, variables })} namePlaceholder="variable" />
        </div>
      </div>
    </Modal>
  );
}
