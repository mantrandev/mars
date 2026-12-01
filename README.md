# Mars

A small local API client. Requests live in one SQLite file on your machine. No account, no cloud.

Written in Rust with [gpui](https://gpui.rs) through [GPUI Kit](https://gpui-kit.com). One codebase for macOS, Windows and Linux.

## What it does

- Send HTTP requests: params, headers, JSON / text / XML / form bodies, bearer and basic auth.
- Group requests into collections and folders.
- Keep any number of workspaces. Each has its own collections and environments.
- Use environment variables in a request as `{{name}}`.
- Export a collection or a whole workspace to one JSON file, and import it back.
- Import from Bruno (collection folder, ZIP export or single-file YAML export), Postman (Collection v2.1), or a cURL command.
- Open requests as tabs. Search requests and run actions with ⌘K.
- Browse an OpenAPI 3 or Swagger 2 file under API Specs, then create a collection or a mock server from it.
- Run mock servers on localhost: routes with `:params`, several responses per route, matching rules on query, header or body, delays, and a live log of hits.
- DevTools (⌘J): Console, Network and Performance.

Edits save on their own, 0.4 seconds after you stop typing.

Bruno's dynamic variables `{{$randomUUID}}`, `{{$timestamp}}`, `{{$isoTimestamp}}` and `{{$randomInt}}` are filled in when a request is sent. In the URL bar a variable shows in color when the selected environment defines it, and in red when it does not.

## Look and keys

Four themes: Ghostty (default), Normal, Galaxy and Daylight. Switch with the button at the right of the top bar, from ⌘K, or from the View menu. The choice, the sidebar width and the request / response split are remembered.

| Keys (Ctrl on Windows and Linux) | Action |
| --- | --- |
| ⌘ Enter | Send the request |
| ⌘ N | New request |
| ⇧ ⌘ N | New collection |
| ⌘ O | Import |
| ⇧ ⌘ E | Export the workspace |
| ⌘ E | Environments |
| ⌘ K | Search and actions |
| ⌘ J | DevTools |
| ⇧ ⌘ O | Open an API spec |
| ⌘ W | Close the tab |
| Ctrl Tab | Next tab |
| Esc | Close a menu or dialog |

Drag the line next to the sidebar, or between request and response, to resize.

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
  app.rs       state and actions (tabs, select, edit, send, import, export)
  shell.rs     title bar, sidebar, tab bar, status bar
  request_view.rs  URL bar, request and response panes
  mock.rs, spec.rs  Mock Server and API Specs screens
  overlays.rs  menus, dialogs and the ⌘K palette
  kv_table.rs  the name / value table used for params, headers, form and variables
src/theme.rs   the Ghostty, Normal, Galaxy and Daylight palettes, fonts and sizes
assets/fonts   Geist and Geist Mono, with their license
src/backend/
  request.rs   fills in {{variables}}, builds the final request
  import/      turns Mars / Postman / Bruno / cURL into one tree shape
  db.rs        SQLite: workspaces, collections, items, environments, settings
  http.rs      sends the request with reqwest on a background thread
  files.rs     reads a Bruno collection folder or ZIP
  mock.rs      the mock server: route matching and a small HTTP server
  openapi.rs   reads OpenAPI files and turns them into requests
```

Every importer produces the same tree, so the database has one import path.

## Where data lives

`mars.db` in the app data folder, under `dev.mantran.mars/`:

- macOS: `~/Library/Application Support/`
- Windows: `%APPDATA%`
- Linux: `~/.local/share/`

A workspace export contains its environments, including any secrets in them. A single-collection export does not.

## Not included

Scripts, tests and assertions, GraphQL / gRPC / WebSocket, multipart and file bodies, OAuth, collection runner, git.

A Bruno or Postman import keeps the request itself and drops scripts, tests, and auth types other than bearer and basic.
