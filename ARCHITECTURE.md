# Elyra architecture

Elyra is organized as a privacy-focused desktop client with a Tauri/Rust core,
local SQLite storage, shared packages, a Rust API server, and a static public
website. Mailbox behavior, cloud calls, diagnostics, cryptography, and secrets
live behind Rust modules. The webview is a presentation layer that talks to the
core through Tauri commands.

## Cloud connection

- REST over HTTPS handles authentication, sync cursors, notifications, relay
  mail, and opt-in crash reports.
- `GET /v1/events/ws` is an authenticated WebSocket stream. A Rust worker in a
  dedicated thread owns the socket, so the access token never reaches the
  webview. It reconnects with exponential backoff and forwards each event to
  the UI as `elyra-cloud-event`; when the stream is unavailable the UI falls
  back to polling notifications.
- Events are scoped to one user: `notification.created`, `notification.read`,
  `sync.cursor.updated` and `mail.sent`, plus `ready`, `resync` and application
  close code `4001` when the token expires.
- Crash reports are off by default. They are built from redacted local
  diagnostics, shown for review before upload, re-redacted, size limited and
  rate limited by the server, and stored per account until the owner deletes
  them.

## Boundaries

- The API stores accounts, sync state, notifications, and optional crash
  reports. It never stores mailboxes, message bodies, IMAP/SMTP passwords, or
  desktop encryption keys.
- Production reverse proxies must forward WebSocket `Upgrade` and `Connection`
  headers; the bundled Caddy and nginx configuration does.

See `ai.md` for the full system diagram and architecture rules.
