import { useState } from 'react';
import { Modal } from './Modal';

type Props = {
  onImportFile: () => Promise<void>;
  onImportBruno: () => Promise<void>;
  onImportCurl: (command: string) => Promise<void>;
  onClose: () => void;
};

export function ImportModal({ onImportFile, onImportBruno, onImportCurl, onClose }: Props) {
  const [curl, setCurl] = useState('');

  return (
    <Modal title="Import" wide onClose={onClose} footer={<button onClick={onClose}>Close</button>}>
      <div className="import">
        <div className="card">
          <div className="k">FILE</div>
          <h3>Mars or Postman</h3>
          <p>A Mars export or a Postman Collection v2.1, as one .json file.</p>
          <button onClick={onImportFile}>Choose file</button>
        </div>
        <div className="card">
          <div className="k">FOLDER</div>
          <h3>Bruno collection</h3>
          <p>A folder with bruno.json or opencollection.yml. Reads .bru and .yml requests.</p>
          <button onClick={onImportBruno}>Choose folder</button>
        </div>
      </div>
      <div className="card">
        <div className="k">CURL</div>
        <textarea
          className="field code short"
          spellCheck={false}
          placeholder="curl -X POST https://api.example.com/users -H 'Content-Type: application/json' -d '{...}'"
          value={curl}
          onChange={(event) => setCurl(event.target.value)}
        />
        <button className="primary" disabled={!curl.trim()} onClick={() => onImportCurl(curl)}>Add request</button>
      </div>
    </Modal>
  );
}
