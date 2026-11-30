import { useEffect, useState, type MouseEvent } from 'react';
import type { Item, Named } from '../lib/types';

export type MenuAction = { label: string; run: () => void; danger?: boolean };

type Props = {
  collections: Named[];
  items: Item[];
  selectedId: number | null;
  onSelect: (id: number) => void;
  onNewCollection: () => void;
  collectionActions: (collection: Named) => MenuAction[];
  itemActions: (item: Item) => MenuAction[];
};

type Menu = { x: number; y: number; actions: MenuAction[] };

export function Sidebar({ collections, items, selectedId, onSelect, onNewCollection, collectionActions, itemActions }: Props) {
  const [closed, setClosed] = useState<Set<string>>(new Set());
  const [menu, setMenu] = useState<Menu | null>(null);

  useEffect(() => {
    if (!menu) {
      return undefined;
    }
    const close = () => setMenu(null);
    window.addEventListener('click', close);
    return () => window.removeEventListener('click', close);
  }, [menu]);

  const toggle = (key: string) =>
    setClosed((current) => {
      const next = new Set(current);
      if (!next.delete(key)) {
        next.add(key);
      }
      return next;
    });

  const openMenu = (event: MouseEvent, actions: MenuAction[]) => {
    event.preventDefault();
    event.stopPropagation();
    setMenu({ x: Math.min(event.clientX, window.innerWidth - 190), y: Math.min(event.clientY, window.innerHeight - actions.length * 30 - 16), actions });
  };

  const renderItems = (collectionId: number, parentId: number | null, depth: number) =>
    items
      .filter((item) => item.collectionId === collectionId && item.parentId === parentId)
      .map((item) => {
        const key = `i${item.id}`;
        const actions = itemActions(item);
        if (item.kind === 'folder') {
          return (
            <div key={key}>
              <div className="row" style={{ paddingLeft: 10 + depth * 14 }} onClick={() => toggle(key)} onContextMenu={(event) => openMenu(event, actions)}>
                <span className="caret">{closed.has(key) ? '▸' : '▾'}</span>
                <span className="name">{item.name}</span>
                <button className="more" onClick={(event) => openMenu(event, actions)} aria-label="Folder actions">⋯</button>
              </div>
              {closed.has(key) ? null : renderItems(collectionId, item.id, depth + 1)}
            </div>
          );
        }
        const method = item.data?.method ?? 'GET';
        return (
          <div
            key={key}
            className={item.id === selectedId ? 'row selected' : 'row'}
            style={{ paddingLeft: 10 + depth * 14 }}
            onClick={() => onSelect(item.id)}
            onContextMenu={(event) => openMenu(event, actions)}
          >
            <span className={`verb m-${method}`}>{method.slice(0, 4)}</span>
            <span className="name">{item.name}</span>
            <button className="more" onClick={(event) => openMenu(event, actions)} aria-label="Request actions">⋯</button>
          </div>
        );
      });

  return (
    <aside className="sidebar">
      <div className="side-head">
        <span className="k">COLLECTIONS</span>
        <button className="ghost" onClick={onNewCollection} title="New collection">＋</button>
      </div>
      <div className="tree">
        {collections.length === 0 ? <div className="muted pad">No collections yet. Create one or import.</div> : null}
        {collections.map((collection) => {
          const key = `c${collection.id}`;
          const actions = collectionActions(collection);
          return (
            <div key={key}>
              <div className="row collection" onClick={() => toggle(key)} onContextMenu={(event) => openMenu(event, actions)}>
                <span className="caret">{closed.has(key) ? '▸' : '▾'}</span>
                <span className="name">{collection.name}</span>
                <button className="more" onClick={(event) => openMenu(event, actions)} aria-label="Collection actions">⋯</button>
              </div>
              {closed.has(key) ? null : renderItems(collection.id, null, 1)}
            </div>
          );
        })}
      </div>
      {menu ? (
        <div className="menu" style={{ left: menu.x, top: menu.y }}>
          {menu.actions.map((action) => (
            <button key={action.label} className={action.danger ? 'menu-item hot' : 'menu-item'} onClick={action.run}>{action.label}</button>
          ))}
        </div>
      ) : null}
    </aside>
  );
}
