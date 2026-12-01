# Mars

> Mars was born because Postman got too heavy.

A small, fast API client. Your requests stay in one file on your computer. Works on macOS, Windows and Linux.

## What you can do

- Send HTTP requests with params, headers, bodies, file uploads and auth (bearer, basic, API key, OAuth2).
- Use variables like `{{token}}`. Each collection has its own environments, and global ones work everywhere.
- Write scripts and tests in JavaScript.
- Run a whole collection at once.
- Import from Postman, Bruno, cURL or an OpenAPI file.
- Send a workspace to Mars on a nearby computer on the same network. The other side types a 6-digit code.
- Run a mock server on your computer.
- Pick a theme: Ghostty, Normal, Galaxy or Daylight.

## Run

Needs Rust 1.100 or newer.

```bash
cargo run
cargo test
cargo bundle --release
```

## Keys

Use Ctrl instead of ⌘ on Windows and Linux.

| Keys | Action |
| --- | --- |
| ⌘ Enter | Send |
| ⌘ N | New request |
| ⌘ K | Search and actions |
| ⌘ E | Environments |
| ⌘ J | DevTools |

## Your data

Everything is saved in `mars.db`, inside `dev.mantran.mars/`:

- macOS: `~/Library/Application Support/`
- Windows: `%APPDATA%`
- Linux: `~/.local/share/`

Not supported yet: GraphQL, gRPC, WebSocket.
