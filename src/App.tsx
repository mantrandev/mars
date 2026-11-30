import { useCallback, useEffect, useRef, useState } from 'react';
import { open, save } from '@tauri-apps/plugin-dialog';
import { api, type Entity } from './lib/api';
import { parseBruno, parseCurl, parseJsonFile, stringifyMars } from './lib/import';
import { buildHttpRequest, normalizeRequest } from './lib/request';
import type { Environment, ImportPayload, Item, KeyValue, Named, RequestData } from './lib/types';
import { EnvironmentModal } from './components/EnvironmentModal';
import { ImportModal } from './components/ImportModal';
import { ConfirmModal, PromptModal } from './components/Modal';
import { RequestEditor } from './components/RequestEditor';
import { ResponseView, type ResponseState } from './components/ResponseView';
import { Sidebar, type MenuAction } from './components/Sidebar';

type Dialog =
  | { kind: 'prompt'; title: string; initial: string; submit: (value: string) => Promise<unknown> }
  | { kind: 'confirm'; message: string; confirm: () => Promise<unknown> }
  | { kind: 'environments' }
  | { kind: 'import' }
  | null;

const SAVE_DELAY_MS = 400;
const stored = (key: string) => Number(localStorage.getItem(key)) || null;
const fileName = (name: string) => `${name.replace(/[^\w.-]+/g, '-').toLowerCase()}.mars.json`;

export default function App() {
  const [workspaces, setWorkspaces] = useState<Named[]>([]);
  const [workspaceId, setWorkspaceId] = useState<number | null>(null);
  const [collections, setCollections] = useState<Named[]>([]);
  const [items, setItems] = useState<Item[]>([]);
  const [environments, setEnvironments] = useState<Environment[]>([]);
  const [environmentId, setEnvironmentId] = useState<number | null>(null);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [responses, setResponses] = useState<Record<number, ResponseState>>({});
  const [dialog, setDialog] = useState<Dialog>(null);
  const [notice, setNotice] = useState<{ text: string; error: boolean } | null>(null);
  const saveTimers = useRef(new Map<number, number>());

  const attempt = useCallback(async <T,>(action: () => Promise<T>, success?: string): Promise<T | undefined> => {
    try {
      const result = await action();
      if (success) {
        setNotice({ text: success, error: false });
      }
      return result;
    } catch (error) {
      setNotice({ text: error instanceof Error ? error.message : String(error), error: true });
      return undefined;
    }
  }, []);

  const loadWorkspace = useCallback(async (id: number) => {
    const [nextCollections, nextItems, nextEnvironments] = await Promise.all([
      api.listCollections(id),
      api.listItems(id),
      api.listEnvironments(id)
    ]);
    setCollections(nextCollections);
    setItems(nextItems.map((item) => (item.kind === 'request' ? { ...item, data: normalizeRequest(item.data) } : item)));
    setEnvironments(nextEnvironments);
    const savedEnvironment = stored(`mars.environment.${id}`);
    setEnvironmentId(nextEnvironments.some((environment) => environment.id === savedEnvironment) ? savedEnvironment : null);
  }, []);

  useEffect(() => {
    attempt(async () => {
      const list = await api.listWorkspaces();
      const saved = stored('mars.workspace');
      setWorkspaces(list);
      setWorkspaceId(list.some((workspace) => workspace.id === saved) ? saved : list[0].id);
    });
  }, [attempt]);

  useEffect(() => {
    if (workspaceId === null) {
      return;
    }
    localStorage.setItem('mars.workspace', String(workspaceId));
    setSelectedId(null);
    attempt(() => loadWorkspace(workspaceId));
  }, [workspaceId, attempt, loadWorkspace]);

  const selected = items.find((item) => item.id === selectedId && item.kind === 'request') ?? null;
  const workspace = workspaces.find((entry) => entry.id === workspaceId) ?? null;
  const reload = () => (workspaceId === null ? Promise.resolve() : loadWorkspace(workspaceId));

  const prompt = (title: string, initial: string, submit: (value: string) => Promise<unknown>) =>
    setDialog({ kind: 'prompt', title, initial, submit });
  const confirm = (message: string, action: () => Promise<unknown>) => setDialog({ kind: 'confirm', message, confirm: action });

  const selectEnvironment = (id: number | null) => {
    setEnvironmentId(id);
    localStorage.setItem(`mars.environment.${workspaceId}`, String(id ?? ''));
  };

  const changeRequest = (id: number, data: RequestData) => {
    setItems((current) => current.map((item) => (item.id === id ? { ...item, data } : item)));
    window.clearTimeout(saveTimers.current.get(id));
    saveTimers.current.set(
      id,
      window.setTimeout(() => {
        saveTimers.current.delete(id);
        attempt(() => api.updateItem(id, data));
      }, SAVE_DELAY_MS)
    );
  };

  const send = async (item: Item) => {
    const variables: KeyValue[] = environments.find((environment) => environment.id === environmentId)?.variables ?? [];
    setResponses((current) => ({ ...current, [item.id]: { loading: true } }));
    try {
      const response = await api.sendRequest(buildHttpRequest(item.data!, variables));
      setResponses((current) => ({ ...current, [item.id]: { loading: false, response } }));
    } catch (error) {
      setResponses((current) => ({ ...current, [item.id]: { loading: false, error: String(error) } }));
    }
  };

  const rename = (entity: Entity, id: number, current: string) =>
    prompt('Rename', current, async (name) => {
      await api.rename(entity, id, name);
      if (entity === 'workspace') {
        setWorkspaces(await api.listWorkspaces());
      } else {
        await reload();
      }
    });

  const newItem = (collectionId: number, parentId: number | null, kind: Item['kind']) =>
    prompt(kind === 'folder' ? 'New folder' : 'New request', kind === 'folder' ? 'New folder' : 'New request', async (name) => {
      const created = await api.createItem(collectionId, parentId, kind, name, kind === 'request' ? normalizeRequest(null) : null);
      await reload();
      if (kind === 'request') {
        setSelectedId(created.id);
      }
    });

  const exportData = (collection: Named | null) =>
    attempt(async () => {
      if (workspaceId === null || workspace === null) {
        return;
      }
      const path = await save({ defaultPath: fileName(collection ? collection.name : workspace.name), filters: [{ name: 'Mars export', extensions: ['json'] }] });
      if (!path) {
        return;
      }
      const trees = await api.exportCollections(workspaceId, collection ? collection.id : null);
      const exportedEnvironments = collection ? [] : environments.map(({ name, variables }) => ({ name, variables }));
      await api.writeTextFile(path, stringifyMars(trees, exportedEnvironments));
      setNotice({ text: `Exported to ${path}`, error: false });
    });

  const importPayload = async (payload: ImportPayload) => {
    if (workspaceId === null) {
      return;
    }
    await api.importData(workspaceId, payload);
    await reload();
    setDialog(null);
    setNotice({ text: `Imported ${payload.collections.map((collection) => collection.name).join(', ')}`, error: false });
  };

  const importFile = () =>
    attempt(async () => {
      const path = await open({ multiple: false, filters: [{ name: 'JSON', extensions: ['json'] }] });
      if (typeof path === 'string') {
        await importPayload(parseJsonFile(await api.readTextFile(path)));
      }
    });

  const importBruno = () =>
    attempt(async () => {
      const path = await open({ directory: true });
      if (typeof path === 'string') {
        const directoryName = path.split(/[\\/]/).filter(Boolean).pop() ?? 'Bruno collection';
        await importPayload(parseBruno(await api.readCollectionDirectory(path), directoryName));
      }
    });

  const importCurl = (command: string) =>
    attempt(async () => {
      if (workspaceId === null) {
        return;
      }
      const node = parseCurl(command);
      const collectionId = selected?.collectionId ?? collections[0]?.id ?? (await api.createCollection(workspaceId, 'Imported')).id;
      const created = await api.createItem(collectionId, null, 'request', node.name, node.request!);
      await reload();
      setSelectedId(created.id);
      setDialog(null);
    });

  const collectionActions = (collection: Named): MenuAction[] => [
    { label: 'New request', run: () => newItem(collection.id, null, 'request') },
    { label: 'New folder', run: () => newItem(collection.id, null, 'folder') },
    { label: 'Rename', run: () => rename('collection', collection.id, collection.name) },
    { label: 'Export', run: () => exportData(collection) },
    {
      label: 'Delete',
      danger: true,
      run: () => confirm(`Delete collection "${collection.name}" and everything in it?`, async () => {
        await api.remove('collection', collection.id);
        await reload();
      })
    }
  ];

  const itemActions = (item: Item): MenuAction[] => [
    ...(item.kind === 'folder'
      ? [
          { label: 'New request', run: () => newItem(item.collectionId, item.id, 'request') },
          { label: 'New folder', run: () => newItem(item.collectionId, item.id, 'folder') }
        ]
      : [
          {
            label: 'Duplicate',
            run: () => attempt(async () => {
              await api.createItem(item.collectionId, item.parentId, 'request', `${item.name} copy`, item.data);
              await reload();
            })
          }
        ]),
    { label: 'Rename', run: () => rename('item', item.id, item.name) },
    {
      label: 'Delete',
      danger: true,
      run: () => confirm(`Delete "${item.name}"?`, async () => {
        await api.remove('item', item.id);
        await reload();
      })
    }
  ];

  const closeAfter = (action: Promise<unknown>) => attempt(async () => {
    await action;
    setDialog(null);
  });

  return (
    <div className="app">
      <header className="topbar">
        <span className="brand">MARS</span>
        <span className="k">WORKSPACE</span>
        <select className="field" value={workspaceId ?? ''} onChange={(event) => setWorkspaceId(Number(event.target.value))}>
          {workspaces.map((entry) => <option key={entry.id} value={entry.id}>{entry.name}</option>)}
        </select>
        <button
          title="New workspace"
          onClick={() => prompt('New workspace', 'New workspace', async (name) => {
            const created = await api.createWorkspace(name);
            setWorkspaces(await api.listWorkspaces());
            setWorkspaceId(created.id);
          })}
        >＋</button>
        <button title="Rename workspace" disabled={!workspace} onClick={() => workspace && rename('workspace', workspace.id, workspace.name)}>Rename</button>
        <button
          title="Delete workspace"
          disabled={!workspace || workspaces.length < 2}
          onClick={() => workspace && confirm(`Delete workspace "${workspace.name}" with all its collections and environments?`, async () => {
            await api.remove('workspace', workspace.id);
            const list = await api.listWorkspaces();
            setWorkspaces(list);
            setWorkspaceId(list[0].id);
          })}
        >Delete</button>
        <span className="spacer" />
        <span className="k">ENV</span>
        <select className="field" value={environmentId ?? ''} onChange={(event) => selectEnvironment(Number(event.target.value) || null)}>
          <option value="">No environment</option>
          {environments.map((environment) => <option key={environment.id} value={environment.id}>{environment.name}</option>)}
        </select>
        <button onClick={() => setDialog({ kind: 'environments' })}>Edit</button>
        <button onClick={() => setDialog({ kind: 'import' })}>Import</button>
        <button onClick={() => exportData(null)}>Export</button>
      </header>

      <div className="body">
        <Sidebar
          collections={collections}
          items={items}
          selectedId={selectedId}
          onSelect={setSelectedId}
          onNewCollection={() => prompt('New collection', 'New collection', async (name) => {
            await api.createCollection(workspaceId!, name);
            await reload();
          })}
          collectionActions={collectionActions}
          itemActions={itemActions}
        />
        <main className="main">
          {selected ? (
            <>
              <RequestEditor
                key={selected.id}
                item={selected}
                data={selected.data!}
                sending={responses[selected.id]?.loading ?? false}
                onChange={(data) => changeRequest(selected.id, data)}
                onSend={() => send(selected)}
              />
              <ResponseView key={`response-${selected.id}`} state={responses[selected.id]} />
            </>
          ) : (
            <div className="blank">
              <div className="brand big">MARS</div>
              <p>Select a request, or create a collection to start.</p>
            </div>
          )}
        </main>
      </div>

      <footer className={notice?.error ? 'statusbar hot' : 'statusbar'} onClick={() => setNotice(null)}>
        {notice ? notice.text : `${collections.length} collections · ${items.filter((item) => item.kind === 'request').length} requests`}
      </footer>

      {dialog?.kind === 'prompt' ? (
        <PromptModal title={dialog.title} initial={dialog.initial} onClose={() => setDialog(null)} onSubmit={(value) => closeAfter(dialog.submit(value))} />
      ) : null}
      {dialog?.kind === 'confirm' ? (
        <ConfirmModal message={dialog.message} onClose={() => setDialog(null)} onConfirm={() => closeAfter(dialog.confirm())} />
      ) : null}
      {dialog?.kind === 'environments' && workspaceId !== null ? (
        <EnvironmentModal
          environments={environments}
          onClose={() => setDialog(null)}
          onSave={(draft) => attempt(async () => {
            const saved = await api.saveEnvironment(draft.id, workspaceId, draft.name.trim(), draft.variables);
            setEnvironments(await api.listEnvironments(workspaceId));
            return saved;
          }, 'Environment saved')}
          onDelete={async (id) => {
            await attempt(async () => {
              await api.remove('environment', id);
              setEnvironments(await api.listEnvironments(workspaceId));
              if (id === environmentId) {
                selectEnvironment(null);
              }
            });
          }}
        />
      ) : null}
      {dialog?.kind === 'import' ? (
        <ImportModal
          onClose={() => setDialog(null)}
          onImportFile={async () => { await importFile(); }}
          onImportBruno={async () => { await importBruno(); }}
          onImportCurl={async (command) => { await importCurl(command); }}
        />
      ) : null}
    </div>
  );
}
