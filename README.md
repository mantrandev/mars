# Mars

A small local API client. Requests live in one SQLite file on your machine. No account, no cloud.

Built with Tauri (Rust) and React. The macOS app is about 7 MB.

## What it does

- Send HTTP requests: params, headers, JSON / text / XML / form bodies, bearer and basic auth.
- Group requests into collections and folders.
- Keep any number of workspaces. Each has its own collections and environments.
- Use environment variables in a request as `{{name}}`.
- Export a collection or a whole workspace to one JSON file, and import it back.
- Import from Postman (Collection v2.1), a Bruno collection folder (`.bru` and `.yml`), or a cURL command.

Edits save on their own, 0.4 seconds after you stop typing.

## Run

```bash
npm install
npm run tauri dev      # run the app
npm run tauri build    # build the app bundle
```

## Test

```bash
npm test                        # import and request-building logic
cd src-tauri && cargo test      # database, HTTP and file commands
```

## How it fits together

```
React UI (src/)
  lib/request.ts    fills in variables, builds the final request
  lib/import/*      turns Mars / Postman / Bruno / cURL into one tree shape
        |
        |  Tauri commands
        v
Rust (src-tauri/src/)
  db.rs      SQLite: workspaces, collections, items, environments
  http.rs    sends the request with reqwest
  files.rs   reads and writes import / export files
```

Every importer produces the same tree, so the database has one import command.

## Where data lives

`mars.db` in the app data folder. On macOS: `~/Library/Application Support/dev.mantran.mars/`.

A workspace export contains its environments, including any secrets in them. A single-collection export does not.

## Not included

Scripts, tests and assertions, GraphQL / gRPC / WebSocket, multipart and file bodies, OAuth, request history, git.

A Bruno or Postman import keeps the request itself and drops scripts, tests, and auth types other than bearer and basic.
