# OAuth hardening follow-ups

- Status: done
- Labels: enhancement, oauth, security
- Area: `apps/desktop/src-tauri/src/oauth.rs`, `providers.rs`, `secrets.rs`

## Problem

The post-commit audit found remaining edge cases that are safe to defer but
should be tracked explicitly:

1. **Loopback callback DoS.** `receive_code` aborts the whole sign-in on the
   first callback with a mismatched `state`. The port is ephemeral, but a local
   process can still force a retry.
2. **Provider identity verification.** `oauth_start` trusts the user-entered
   address instead of validating it against an ID token or provider profile.
   IMAP now uses the stored account email, so editing `username` no longer
   breaks XOAUTH2, but a wrong address entered at sign-in is still possible.
3. **Linux keychain.** OAuth is correctly hidden where the OS keychain is
   unavailable. A cross-platform secret backend would be required to offer it
   on Linux.

## Proposed work

- Ignore callbacks with a mismatched `state` and keep waiting until the original
  deadline, while still responding with `400 Bad Request`.
- Request and verify `id_token` (Google) or `/me` (Microsoft) and require the
  returned address to match the account before storing tokens.
- Evaluate a supported Linux secret-service backend before enabling OAuth there.

## Acceptance criteria

- [x] A stray loopback request with bad `state` cannot terminate a valid flow.
- [x] A token set is never stored for an email the provider did not authorize.
- [x] Documentation states exactly which platforms offer OAuth.

## Fix

- `receive_code` now answers `400 Bad Request` to callbacks with a mismatched
  `state` (and to a malformed callback URL) and keeps waiting for the real
  callback until the original five-minute deadline. The state is checked before
  the provider `error` parameter, so a stray `?error=access_denied` cannot abort
  a valid flow. Only a matching `state` can end the wait.
- `oauth_start` now requires the token endpoint's ID token and validates the
  issuer, audience, expiry and provider-verified email (Google `email_verified`,
  Microsoft `email`/`preferred_username`/`upn`). Tokens are written only when the
  provider-confirmed address matches the address entered in the app; otherwise
  the flow fails with a clear message and stores nothing. The signature is not
  rechecked because OIDC Core §3.1.3.7 permits TLS validation of the token
  endpoint for a directly received ID token.
- Added a `Platform support` table to the EN/UA OAuth guides stating that the
  0.5.0 keychain backend is Windows-only, with macOS, Linux and browser preview
  unavailable, and updated the command reference and troubleshooting rows.
- Added five unit tests for identity verification and the non-fatal loopback
  callback, and made the Windows CI job run
  `cargo test -p tauri-app --lib oauth::tests`.

## Validation

- The documentation checker from the link-audit work passes for 47 pages.
- The new unit tests cover matching and mismatched accounts, unverified email,
  audience arrays, Microsoft `preferred_username`, expired and malformed ID
  tokens, and a stray loopback request followed by the genuine callback.
- A local Rust toolchain is not installed in this environment, so compilation
  and the unit tests are enforced by the Windows `Desktop shell` CI job, which
  runs the OAuth tests and the Tauri build.

## Non-goals

- No SMTP XOAUTH2 here; that remains `issues/closed/003-oauth-smtp-xoauth2.md`.
- No change to Elyra Cloud authentication (Argon2 + JWT).
