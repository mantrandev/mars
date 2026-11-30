import { invoke } from '@tauri-apps/api/core';
import type {
  CollectionTree,
  Environment,
  HttpRequest,
  HttpResponse,
  ImportPayload,
  Item,
  KeyValue,
  Named,
  RequestData,
  TextFile
} from './types';

export type Entity = 'workspace' | 'collection' | 'item' | 'environment';

export const api = {
  listWorkspaces: () => invoke<Named[]>('list_workspaces'),
  createWorkspace: (name: string) => invoke<Named>('create_workspace', { name }),
  listCollections: (workspaceId: number) => invoke<Named[]>('list_collections', { workspaceId }),
  createCollection: (workspaceId: number, name: string) => invoke<Named>('create_collection', { workspaceId, name }),
  listItems: (workspaceId: number) => invoke<Item[]>('list_items', { workspaceId }),
  createItem: (collectionId: number, parentId: number | null, kind: Item['kind'], name: string, data: RequestData | null) =>
    invoke<Item>('create_item', { collectionId, parentId, kind, name, data }),
  updateItem: (id: number, data: RequestData) => invoke<void>('update_item', { id, data }),
  rename: (entity: Entity, id: number, name: string) => invoke<void>('rename_entity', { entity, id, name }),
  remove: (entity: Entity, id: number) => invoke<void>('delete_entity', { entity, id }),
  listEnvironments: (workspaceId: number) => invoke<Environment[]>('list_environments', { workspaceId }),
  saveEnvironment: (id: number | null, workspaceId: number, name: string, variables: KeyValue[]) =>
    invoke<Environment>('save_environment', { id, workspaceId, name, variables }),
  importData: (workspaceId: number, payload: ImportPayload) => invoke<void>('import_data', { workspaceId, ...payload }),
  exportCollections: (workspaceId: number, collectionId: number | null) =>
    invoke<CollectionTree[]>('export_collections', { workspaceId, collectionId }),
  sendRequest: (request: HttpRequest) => invoke<HttpResponse>('send_request', { request }),
  readTextFile: (path: string) => invoke<string>('read_text_file', { path }),
  writeTextFile: (path: string, content: string) => invoke<void>('write_text_file', { path, content }),
  readCollectionDirectory: (path: string) => invoke<TextFile[]>('read_collection_directory', { path })
};
