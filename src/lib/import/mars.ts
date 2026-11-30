import { keyValue, normalizeRequest } from '../request';
import type { CollectionTree, EnvironmentInput, ImportPayload, TreeNode } from '../types';

export const MARS_FORMAT_VERSION = 1;

const normalizeNodes = (nodes: unknown): TreeNode[] =>
  Array.isArray(nodes)
    ? nodes
        .filter((node) => node && typeof node === 'object')
        .map((node) =>
          node.kind === 'folder'
            ? { kind: 'folder', name: String(node.name || 'Folder'), items: normalizeNodes(node.items) }
            : { kind: 'request', name: String(node.name || 'Request'), request: normalizeRequest(node.request) }
        )
    : [];

export const parseMars = (file: any): ImportPayload => {
  if (!file || file.mars !== MARS_FORMAT_VERSION) {
    throw new Error('Not a Mars export file');
  }
  const collections = Array.isArray(file.collections) ? file.collections : [];
  const environments = Array.isArray(file.environments) ? file.environments : [];
  return {
    collections: collections.map((collection: any) => ({
      name: String(collection.name || 'Collection'),
      items: normalizeNodes(collection.items)
    })),
    environments: environments.map((environment: any) => ({
      name: String(environment.name || 'Environment'),
      variables: Array.isArray(environment.variables)
        ? environment.variables.map((variable: any) => keyValue(variable.name, variable.value, variable.enabled !== false))
        : []
    }))
  };
};

export const stringifyMars = (collections: CollectionTree[], environments: EnvironmentInput[]) =>
  JSON.stringify({ mars: MARS_FORMAT_VERSION, collections, environments }, null, 2);
