import { useEffect, useRef, useState, type ReactNode } from 'react';

type ModalProps = { title: string; onClose: () => void; children: ReactNode; footer?: ReactNode; wide?: boolean };

export function Modal({ title, onClose, children, footer, wide }: ModalProps) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        onClose();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onClose]);

  return (
    <div className="overlay" onMouseDown={onClose}>
      <div className={wide ? 'modal wide' : 'modal'} onMouseDown={(event) => event.stopPropagation()}>
        <div className="modal-head">
          <span>{title}</span>
          <button className="ghost" onClick={onClose} aria-label="Close">×</button>
        </div>
        <div className="modal-body">{children}</div>
        {footer ? <div className="modal-foot">{footer}</div> : null}
      </div>
    </div>
  );
}

type PromptProps = { title: string; initial: string; onSubmit: (value: string) => void; onClose: () => void };

export function PromptModal({ title, initial, onSubmit, onClose }: PromptProps) {
  const [value, setValue] = useState(initial);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    input.current?.focus();
    input.current?.select();
  }, []);

  const submit = () => {
    if (value.trim()) {
      onSubmit(value.trim());
    }
  };

  return (
    <Modal
      title={title}
      onClose={onClose}
      footer={<>
        <button onClick={onClose}>Cancel</button>
        <button className="primary" disabled={!value.trim()} onClick={submit}>Save</button>
      </>}
    >
      <input
        ref={input}
        className="field"
        value={value}
        spellCheck={false}
        onChange={(event) => setValue(event.target.value)}
        onKeyDown={(event) => event.key === 'Enter' && submit()}
      />
    </Modal>
  );
}

type ConfirmProps = { message: string; onConfirm: () => void; onClose: () => void };

export function ConfirmModal({ message, onConfirm, onClose }: ConfirmProps) {
  return (
    <Modal
      title="Confirm"
      onClose={onClose}
      footer={<>
        <button onClick={onClose}>Cancel</button>
        <button className="danger" onClick={onConfirm}>Delete</button>
      </>}
    >
      <p>{message}</p>
    </Modal>
  );
}
