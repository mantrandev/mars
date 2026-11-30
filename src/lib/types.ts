export type KeyValue = { name: string; value: string; enabled: boolean };

export type BodyMode = 'none' | 'json' | 'text' | 'xml' | 'form';
export type AuthMode = 'none' | 'bearer' | 'basic';

export type RequestData = {
  method: string;
  url: string;
  params: KeyValue[];
  headers: KeyValue[];
  body: { mode: BodyMode; text: string; form: KeyValue[] };
  auth: { mode: AuthMode; token: string; username: string; password: string };
};

export type Named = { id: number; name: string };

export type Item = {
  id: number;
  collectionId: number;
  parentId: number | null;
  kind: 'folder' | 'request';
  name: string;
  data: RequestData | null;
};

export type Environment = { id: number; name: string; variables: KeyValue[] };
export type EnvironmentInput = { name: string; variables: KeyValue[] };

export type TreeNode = { kind: 'folder' | 'request'; name: string; request?: RequestData | null; items?: TreeNode[] };
export type CollectionTree = { name: string; items: TreeNode[] };
export type ImportPayload = { collections: CollectionTree[]; environments: EnvironmentInput[] };

export type HttpRequest = {
  method: string;
  url: string;
  headers: [string, string][];
  body: string | null;
  timeoutMs: number;
};

export type HttpResponse = {
  status: number;
  statusText: string;
  headers: [string, string][];
  body: string;
  size: number;
  durationMs: number;
};

export type TextFile = { path: string; content: string };
