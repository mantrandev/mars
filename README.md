# Mars

A small local API client. Requests live in one SQLite file on your machine. No account, no cloud.

Written in Rust with [gpui](https://gpui.rs) through [GPUI Kit](https://gpui-kit.com). One codebase for macOS, Windows and Linux.

## What it does

- Send HTTP requests: params, headers, JSON / text / XML / form bodies, bearer and basic auth.
- Group requests into collections and folders.
- Keep any number of workspaces. Each has its own collections and environments.
- Use environment variables in a request as `{{name}}`.
- Export a collection or a whole workspace to one JSON file, and import it back.
- Import from Postman (Collection v2.1), a Bruno collection folder (`.bru` and `.yml`), or a cURL command.

Edits save on their own, 0.4 seconds after you stop typing.

## Run

Needs Rust 1.100 or newer.

```bash
cargo run              # run the app
cargo test             # request building, imports, database, HTTP, files
cargo bundle --release # build the app bundle (install with: cargo install cargo-bundle)
```

On Linux, gpui needs the usual X11 / Wayland and Vulkan development packages.

## How it fits together

```
src/ui/        gpui window: topbar, collection tree, request editor, response, dialogs
  app.rs       state and actions (select, edit, send, import, export)
  view.rs      drawing
  kv_table.rs  the name / value table used for params, headers, form and variables
src/theme.rs   colors, font and sizes in one place
src/backend/
  request.rs   fills in {{variables}}, builds the final request
  import/      turns Mars / Postman / Bruno / cURL into one tree shape
  db.rs        SQLite: workspaces, collections, items, environments, settings
  http.rs      sends the request with reqwest on a background thread
  files.rs     reads a Bruno collection folder
```

Every importer produces the same tree, so the database has one import path.

## Where data lives

`mars.db` in the app data folder, under `dev.mantran.mars/`:

- macOS: `~/Library/Application Support/`
- Windows: `%APPDATA%`
- Linux: `~/.local/share/`

A workspace export contains its environments, including any secrets in them. A single-collection export does not.

## Not included

Scripts, tests and assertions, GraphQL / gRPC / WebSocket, multipart and file bodies, OAuth, request history, git.

A Bruno or Postman import keeps the request itself and drops scripts, tests, and auth types other than bearer and basic.
