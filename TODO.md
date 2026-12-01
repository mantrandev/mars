# TODO

Mars still lacks three request types that Bruno has: GraphQL, gRPC and WebSocket. They are listed from least to most work.

| Type | Now | Size |
| --- | --- | --- |
| GraphQL | Imported as a JSON body `{ query, variables }`. It sends, but there is no GraphQL editor. | Small |
| WebSocket | Dropped on import. Mars cannot open a socket. | Medium |
| gRPC | Dropped on import. Mars cannot call gRPC. | Large |

## 1. GraphQL

A GraphQL request is an HTTP POST with a JSON body, so the send path already works.

- [ ] Add `BodyMode::GraphQl` with two fields: `query` and `variables`.
- [ ] Body tab: a query editor and a JSON variables editor, side by side.
- [ ] Send the body as `{ "query": ..., "variables": ... }` with `Content-Type: application/json`.
- [ ] Schema: run the introspection query and cache the result per URL.
- [ ] Query editor: autocomplete fields from the schema.
- [ ] Docs panel: browse types from the schema.
- [ ] Import: Bruno `body:graphql` and `body:graphql:vars`, and Postman `graphql` bodies, map to the new mode instead of JSON.
- [ ] Export and round-trip tests.

## 2. WebSocket

A socket stays open, so it does not fit the one-shot `execute()` in `src/backend/run.rs`.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Connecting: Connect
    Connecting --> Open: handshake ok
    Connecting --> Closed: error
    Open --> Open: send / receive message
    Open --> Closed: Disconnect or server close
    Closed --> Connecting: Reconnect
```

- [ ] Add an item kind `WebSocket` with a URL, headers and a list of saved messages.
- [ ] Backend: `tungstenite` on a background thread. Use channels for outgoing messages and for incoming events.
- [ ] UI: a Connect / Disconnect button, a message composer (text or JSON), and a live message log with time, direction and size.
- [ ] Apply `{{variables}}` and auth headers to the handshake.
- [ ] Show the connection in DevTools > Network.
- [ ] Import: Bruno `type: websocket` items, which are dropped today.
- [ ] Tests against a local echo server.

## 3. gRPC

gRPC needs a schema before Mars can build a call, and it runs over HTTP/2. This is the largest of the three.

- [ ] Get the schema two ways: load `.proto` files, or ask the server through server reflection.
- [ ] Encode and decode messages dynamically from the schema (`prost-reflect`).
- [ ] Transport: `tonic` on a small `tokio` runtime, kept apart from the gpui executor.
- [ ] Add an item kind `Grpc` with a server URL, service, method, metadata and a JSON message.
- [ ] UI: pick a service and method from the schema, then edit the message as JSON with a template generated from the schema.
- [ ] Unary calls first. Then server streaming, client streaming and bidirectional streaming, which reuse the WebSocket message log.
- [ ] TLS, plaintext, and metadata (`authorization` and others).
- [ ] Import: Bruno gRPC items.
- [ ] Tests against a local test server.

## Shared work

- [ ] `ItemKind` and the database need a request type field. Plain HTTP stays the default.
- [ ] Sidebar and tab labels: show `GQL`, `WS` or `gRPC` in place of the HTTP method.
- [ ] Remove each type from "Not included" in the README once it ships.
