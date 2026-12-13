[200 OK] Поліпшено автооновлення десктопа та автоматизацію Dependabot PR:

- Updater UX: у pps/desktop/src-tauri/src/updates.rs та pps/desktop/src/main.js статус/повідомлення для актуальної версії тепер показує "Elyra is up to date" (замість загального "latest version"); виправлено пошкоджені символи в UI оновлення.
- Десктоп: додано періодичну фонову перевірку оновлень кожні 6 годин під час роботи застосунку (лише коли увімкнено auto-check) і пункт "Check for updates" у command palette.
- GitHub automation: додано .github/workflows/dependabot-automerge.yml (для PR від dependabot[bot] вмикає gh pr merge --auto --squash після required checks). Оновлено .github/dependabot.yml (labels для Dependabot PR). Через GitHub API увімкнено llow_auto_merge=true та llow_update_branch=true у репозиторії.
- PR: https://github.com/imtiredwhenitalk/Elyra/pull/61 (auto-merge увімкнено після checks).

Файли: .github/dependabot.yml, .github/workflows/dependabot-automerge.yml, apps/desktop/src/main.js, apps/desktop/src-tauri/src/updates.rs, apps/desktop/src/index.html, changes.md
[200 OK] Створено GitHub issues з готових локальних файлів issues/open/ та виправлено візуальні артефакти на сайті:

- GitHub: створено issue #56 “SMTP XOAUTH2 for OAuth-connected accounts” (з issues/open/003-oauth-smtp-xoauth2.md), #57 “Authenticated WebSocket live updates” (з issues/open/004-websocket-live-updates.md), #58 “Migrate off the IMAP alpha dependency” (з issues/open/008-imap-stable-migration.md).
- web/index.html: виправлено пошкоджені символи кодування (ем-даш/крапка/стрілки/“→”/копірайт/статуси в превʼю), через які текст і UI-значки відображалися як “�?”/“”; додано og:image та Twitter meta з превʼю Elyra.png.
- Elyra.png: додано зображення для соціального превʼю сайту (використовується в meta-тегах).

Файли: web/index.html, Elyra.png, changes.md
[200 OK] Closed the concrete engineering issues #13, #15, #16, #18 and #44:

CI and formatting (#13): `Rust` now runs `cargo fmt --all -- --check` and
`cargo test --locked -p tauri-app --lib` on Windows, and checks
`main.js`, `services/tauri.js`, `services/account.js` and `web/app.js` with
`node --check`. The whole Rust tree was reformatted so the check starts clean,
and the two test-compilation fixes from the OAuth branch (missing
`imap::Authenticator` import, unused `remote_error` binding) were applied. The
first CI run exposed one pre-existing test bug: `redaction_limits_length` fed
2000 `x` characters, which the token heuristics correctly collapsed to
`[redacted]`, so the length assertion compared 10 against 600. The test now uses
prose, which exercises the 600-character cap itself.

Content Security Policy (#15): the desktop build now sends a strict CSP from
`tauri.conf.json`, mirrored by a meta tag in `index.html` for the browser
preview. Scripts are limited to the app origin, framing and objects are
blocked, and the only network origins are the app, the Tauri IPC bridge and
user-configured HTTP/HTTPS servers. A `securitypolicyviolation` listener records
`csp.violation` events in local diagnostics.

Flatpak (#16): added the offline manifest
`packaging/flatpak/com.elyra.desktop.yml`, a metainfo file, packaging notes and
a Linux release step that builds `Elyra-latest-x64.flatpak` from the same `.deb`
binary and publishes it with a SHA-256 checksum. The Flatpak steps are additive
and do not fail the release: if `flatpak-builder` or the runtime download breaks,
the AppImage and `.deb` assets still ship. Sandbox permissions are limited to
network, Wayland/X11, GPU, the secret service and Downloads; the SQLite mailbox
lives in the already-persisted app data directory. Documented in both Linux
guides.

Release signing (#18): the Windows release workflow now validates `latest.json`
before publishing — manifest version, absolute HTTPS asset URLs, non-empty
signatures for every platform entry, and the presence of the embedded
`UPDATE_PUBLIC_KEY`. Documentation covers the new validation alongside the
existing key-rotation and missing-secret behaviour. Publishing a signed feed
still requires the repository owner to configure `TAURI_SIGNING_PRIVATE_KEY`
(and optionally its password) as a secret; without it the release stays unsigned
and no `latest.json` is attached.

Desktop UX and local network (#44): added
`infrastructure/deployment/local-link.sh`, which detects the server LAN IP and
prints the website, API base and health URLs (with `--ip`, `--port`, `--json`
and a warning when `WEB_BIND=127.0.0.1` prevents remote access). Message rows
now distinguish sent, draft and received mail with a direction chip and styling,
and new IMAP imports can raise a desktop notification when the setting is
enabled. Both deployment guides document the helper.

Files changed: `.github/workflows/rust.yml`,
`.github/workflows/release.yml`, `.github/workflows/linux-release.yml`,
`apps/desktop/src-tauri/tauri.conf.json`, `apps/desktop/src/index.html`,
`apps/desktop/src/main.js`, `apps/desktop/src/styles.css`,
`apps/desktop/services/sendemail.rs`, `apps/desktop/src-tauri/src/*.rs`
(rustfmt plus the OAuth/provider test fixes), `apps/launcher/src/main.rs`,
`packages/crypto/src/lib.rs`, `server/src/mailer.rs`,
`server/tests/database_integration.rs`, new
`infrastructure/deployment/local-link.sh`, new
`packaging/flatpak/com.elyra.desktop.yml`, new
`packaging/flatpak/com.elyra.desktop.metainfo.xml`, new
`packaging/flatpak/README.md`, `.gitignore`, `README.md`, `README.ua.md`,
`task.md`, `web/index.html`, `docs/en/linux.md`, `docs/ua/linux.md`,
`docs/en/security.md`, `docs/ua/security.md`,
`docs/en/desktop-updates.md`, `docs/ua/desktop-updates.md`,
`docs/en/deploy/SERVER.md`, `docs/ua/deploy/SERVER.md`,
`docs/en/README.md`, `docs/ua/README.md`, `docs/en/development.md`,
`docs/ua/development.md`, `changes.md`.

Validation: [OK] `node --check` passes for all four frontend entries;
[OK] `python infrastructure/ci/check_docs.py` passes for 47 pages;
[OK] workflow and Flatpak YAML parse; [OK] `bash -n` accepts
`local-link.sh`; Rust formatting was applied locally and the Rust test/format
checks are enforced by the Windows and Linux CI jobs.

[200 OK] Hardened provider OAuth against stray loopback requests and account mix-ups:

`receive_code` now answers `400 Bad Request` to callbacks whose `state` does not
match (and to malformed callback URLs) and keeps waiting for the genuine callback
until the original deadline; the state is verified before the provider `error`
parameter, so a local stray request can no longer abort a valid sign-in.
`oauth_start` now requires the token endpoint's ID token and checks its issuer,
audience, expiry and provider-verified email before writing anything, so tokens
are stored only for the address the provider confirmed. Added a Platform support
table to the EN/UA OAuth guides and updated the command reference and
troubleshooting rows. The Windows CI job now runs the OAuth unit tests, and the
existing XOAUTH2 unit test compiles again (it was missing the
`imap::Authenticator` trait import and had never been built).

Files changed: `apps/desktop/src-tauri/src/oauth.rs`,
`apps/desktop/src-tauri/src/providers.rs`, `.github/workflows/rust.yml`,
`docs/en/oauth.md`, `docs/ua/oauth.md`, `docs/en/reference/tauri-commands.md`,
`docs/ua/reference/tauri-commands.md`, `issues/README.md`,
`issues/closed/006-oauth-hardening.md` (moved from `issues/open/`), `changes.md`.

Validation: [OK] five new unit tests cover identity verification and the
non-fatal loopback callback; [OK] the documentation checker passes for 47 pages;
[OK] the Windows `Desktop shell` job compiles the lib tests and runs
`cargo test -p tauri-app --lib oauth::tests` before the Tauri build.

[200 OK] Added a bilingual documentation link and anchor audit:

Added `infrastructure/ci/check_docs.py`, a dependency-free Python 3 checker for
relative links and images, `#fragment` anchors (explicit `<a id>` anchors and
GitHub heading slugs), reciprocal EN/UA language switchers, mirrored page pairs,
and English explicit anchors missing from the Ukrainian counterpart. Targets are
compared with exact letter case, so a link that works only on a case-insensitive
filesystem fails locally instead of waiting for Linux CI. Fixed the 14 links that
used `architecture.md` instead of the tracked `ARCHITECTURE.md` in both
documentation trees, and the same path in `ai.md`. Added twelve unit tests in
`infrastructure/ci/test_check_docs.py`, the `Docs` workflow
(`.github/workflows/docs.yml`) for documentation changes and pushes to `main`,
and a `workflow_dispatch` entry point on the `Rust` workflow so checks can be
started manually, and local run instructions in both development guides. Updated
the local issue index and moved 005 to `issues/closed/`.

Files changed: new `infrastructure/ci/check_docs.py`, new
`infrastructure/ci/test_check_docs.py`, new `.github/workflows/docs.yml`,
`.github/workflows/rust.yml`,
`docs/en/development.md`, `docs/ua/development.md`, `docs/en/ARCHITECTURE.md`,
`docs/en/README.md`, `docs/en/server.md`, `docs/en/reference/tauri-commands.md`,
`docs/ua/ARCHITECTURE.md`, `docs/ua/README.md`, `docs/ua/server.md`,
`docs/ua/reference/tauri-commands.md`, `ai.md`, `issues/README.md`,
`issues/closed/005-full-bilingual-link-audit.md` (moved from `issues/open/`),
`.gitignore` (Python caches), `changes.md`.

Validation: [OK] `python infrastructure/ci/check_docs.py` passes for 47 pages;
[OK] `python -m unittest discover -s infrastructure/ci -p "test_*.py"` reports
12 passing tests; [OK] the `Docs` CI job that first caught the letter-case links
passes after the fix.

[200 OK] Added deployment autoconfiguration and OpenCode server context:

Added `infrastructure/deployment/setup.sh`, which detects or accepts the server
IPv4, optionally configures a Caddy domain/TLS, creates `.env.prod` once with
random secrets (never printed, mode 600), preserves existing secrets on reruns,
and always refreshes the gitignored `.deploy/host.env` with IP, domain, website,
API and health URLs. Non-secret overrides are applied on later runs so switching
between HTTP and HTTPS keeps `WEB_BIND` consistent.

Added project-level agent guidance for tomorrow's server session: `AGENTS.md`
(auto-loaded by OpenCode), `opencode.jsonc` with the Ukrainian agent runbook as
an instruction, `/deploy-next` and `/deploy-status` commands, bilingual
`docs/*/deploy/AGENT.md` runbooks, and the `DEPLOY_START.md` quick card. Updated
`.gitignore` for `.deploy/` and `backups/`, plus the EN/UA README and docs
indexes. No architecture or Compose changes were made.

Files changed: new `infrastructure/deployment/setup.sh`, new `AGENTS.md`, new
`opencode.jsonc`, new `.opencode/commands/deploy-next.md`, new
`.opencode/commands/deploy-status.md`, new `docs/en/deploy/AGENT.md`, new
`docs/ua/deploy/AGENT.md`, new `DEPLOY_START.md`, `.gitignore`, `changes.md`,
`README.md`, `README.ua.md`, `docs/README.md`, `docs/en/README.md`,
`docs/ua/README.md`.

Validation: [OK] `bash -n` on the new script; [OK] five isolated run scenarios
(first run, IP change, switch to TLS, switch back to HTTP, missing TLS domain)
with no placeholder secrets and unchanged secret values; [OK] JSON parse of
`opencode.jsonc`; [OK] Markdown link and `git diff --check` audits. The script
uses only existing deployment inputs; no local Docker daemon was required.

[200 OK] Removed stale "OAuth is next" copy after the 0.5.0 release:

The website's roadmap card and Gmail/Outlook FAQ now describe IMAP OAuth with
PKCE as shipped, with SMTP XOAUTH2 and scheduled sync as the remaining work.
The matching Rust changelog entry in `diagnostics.rs` was corrected too.

[200 OK] Bumped the release line to 0.5.0 for the OAuth update:

All authoritative version files, lockfiles, UI fallbacks and current-release
EN/UA docs now describe 0.5.0. The desktop changelog and public website lead
with provider OAuth/PKCE for IMAP and the dependency security cleanup, while
historical 0.4.0 entries stay intact. Tagging `v0.5.0` after this lands triggers
`Release Windows` and `Release Linux` to build the new installers, AppImage and
.deb packages.

Validation: [OK] version consistency across manifests, lockfiles, UI fallbacks,
README, website and bilingual docs; [OK] JavaScript and JSON syntax checks;
[OK] Markdown link audit. The PR's Linux core and Windows desktop checks are
the build source of truth.

[200 OK] Cleared all open dependency security alerts and enabled weekly dependency PRs:

GitHub reported 13 Dependabot alerts on `main`: four rustls advisories in both the
workspace and stale desktop lockfiles, two glib soundness alerts, one
lexical-core soundness alert through `imap`/`nom`, and two jsonwebtoken type
confusion alerts. The workspace now uses `jsonwebtoken` 10.4.0 with the `rust_crypto` provider and
`HS256` pinned explicitly, `rustls` 0.23.46, Tauri 2.13.0 with GTK 0.19/`glib` 0.22.11,
and `imap` 3.0.0-alpha.15 whose `nom` 7 parser removes `lexical-core` 0.7 from
the graph. `providers.rs` now connects through `imap::ClientBuilder` and
`imap::Connection`; the unused `native-tls` connector and stale nested
`Cargo.lock` are removed. `@tauri-apps/api` 2.13.0 and `@tauri-apps/cli` 2.12.6
keep the Node side aligned with the Rust crate. A new `.github/dependabot.yml`
opens weekly Cargo and npm update PRs. Migration off the IMAP pre-release is tracked in
`issues/open/008-imap-stable-migration.md`.

Files changed: `Cargo.lock`, `server/Cargo.toml`, `server/src/auth.rs`,
`apps/desktop/src-tauri/Cargo.toml`, `apps/desktop/src-tauri/src/providers.rs`,
deleted `apps/desktop/src-tauri/Cargo.lock`, new `.github/dependabot.yml`,
EN/UA security and development docs, `issues/README.md`, new
`issues/closed/007-dependency-security-alerts.md`, new
`issues/open/008-imap-stable-migration.md`, and this changelog.

Validation: [OK] `cargo metadata --locked --no-deps`; [OK] lockfile versions
checked with `cargo tree --locked` and direct lockfile inspection; [OK]
`rustfmt --check` on touched Rust files; [OK] `npm install --package-lock-only`
with 0 vulnerabilities. Full local Rust compilation remains blocked by missing
MSVC `link.exe`; the PR status checks are the build source of truth. The first
PR run exposed and fixed the missing jsonwebtoken crypto provider and the
Tauri npm/Rust version mismatch and the `imap` 3 `Fetches::iter()` API change.

[200 OK] Hardened OAuth, keychain handling, and server migration after post-commit audit:

A follow-up audit found and fixed three upgrade/user-visible problems. Google
revocation now resolves canonical provider ids (`google`/`microsoft`) from the
token set rather than account preset ids, posts the refresh token when present,
and checks the HTTP response. OAuth buttons are hidden unless both a client ID
and a working OS keychain exist, and `oauth_start` fails before opening a
browser when keychain storage is unavailable. The server now detects duplicate
normalized emails before normalizing rows, reports the conflicting address, and
only then creates the `lower(email)` unique index, so upgrades fail with an
actionable message instead of an opaque schema error.

Also fixed: failed integration validation no longer deletes a previously valid
API key; expired cloud sessions are discarded even when keychain deletion
fails; poisoned outbox locks recover instead of disabling future flushes;
`connected` is false for unusable expired sessions; IMAP XOAUTH2 uses the stored
account email rather than the editable password username; converting a password
account to OAuth clears the stale IMAP password secret; and token endpoint 400/401
errors include a reconnect hint.

Files changed: `apps/desktop/src-tauri/src/{oauth.rs,providers.rs,cloud.rs,integrations.rs,sync.rs}`, `server/src/database.rs`, EN/UA OAuth, server, troubleshooting and Tauri command docs, `issues/closed/001-provider-oauth-pkce.md`, `issues/closed/002-rust-and-api-bug-fixes.md`, `issues/README.md`, new `issues/open/006-oauth-hardening.md`, and this changelog.

Validation: [OK] `rustfmt --check` on touched Rust files; [OK] `node --check` on
desktop JavaScript; [OK] bilingual Markdown link/switcher check over 55 files; [OK]
`git diff --check`. Local Rust compilation is still blocked by missing MSVC
`link.exe`.

[200 OK] Added provider OAuth with PKCE for Gmail/Outlook IMAP and fixed concrete Rust/API bugs:

The desktop client now implements OAuth 2.0 Authorization Code + PKCE as a
public native client. `apps/desktop/src-tauri/src/oauth.rs` binds an ephemeral
loopback listener, opens the browser, validates `state`, exchanges the code with
`code_verifier`, and stores token JSON in the OS keychain under
`oauth-account-<id>`. Client IDs are supplied through
`ELYRA_GOOGLE_CLIENT_ID` / `ELYRA_MICROSOFT_CLIENT_ID` at build or runtime;
no client secret is embedded. `oauth_providers`, `oauth_start`, `oauth_status`
and `oauth_revoke` are registered in `lib.rs`, and the webview receives only
`OAuthSessionView` metadata. IMAP sync uses `AUTHENTICATE XOAUTH2` and refreshes
tokens before expiry. SMTP XOAUTH2 is explicitly not implemented and remains an
open issue.

Account metadata carries `auth_method`, and the account modal offers OAuth
sign-in/disconnect for Gmail and Outlook. OAuth-only accounts are hidden from
direct SMTP sending. Saving a password account clears a stale OAuth token;
deleting an account clears both keychain entries.

Bug fixes: normalized email identity on the server (trim + lowercase) with a
`lower(email)` unique index and case-insensitive lookup; SMTP tests now exercise
the real `lettre` transport instead of only opening a socket; outbox flushes are
serialized to prevent duplicate delivery; expired or malformed cloud sessions
are discarded instead of being shown as signed in; integration API keys are
stored only after validation; and HTTP Bearer scheme parsing is
case-insensitive per RFC 7235.

Files changed: new `apps/desktop/src-tauri/src/oauth.rs`; `Cargo.toml`,
`Cargo.lock`, `lib.rs`, `providers.rs`, `secrets.rs`, `cloud.rs`,
`integrations.rs`, `sync.rs`, desktop `main.js` and `styles.css`; `server/src/api.rs`,
`server/src/users.rs`, `server/src/database.rs`; `task.md` and this changelog.
New EN/UA pages `docs/en/oauth.md` and `docs/ua/oauth.md` plus reciprocal
indexes, user guides, command/configuration/security references; new issue
templates and local issue files under `.github/ISSUE_TEMPLATE/` and `issues/`.

Validation: [OK] RFC 7636 PKCE vector, state/URL, email normalization, Bearer
scheme, and expired-session tests added; [OK] `cargo fmt` applied to touched
Rust files; [OK] `node --check` for desktop JavaScript; [OK] `cargo metadata`;
[OK] `git diff --check`; [OK] bilingual Markdown link/switcher check over 49 files. Full Rust compilation could not run locally because
MSVC `link.exe` is unavailable; CI remains the build source of truth.

[200 OK] Made the documentation and repository README available in English and Ukrainian:

Moved the canonical documentation set to `docs/en/` and added a full Ukrainian translation under `docs/ua/` (20 files per language: guides, architecture, security, server/API, deployment runbooks, configuration and Tauri command references). Added a language selector at `docs/README.md` and a reciprocal language switcher at the top of every documentation page. The repository landing page now exists as `README.md` (English) and `README.ua.md` (Ukrainian).

English pages keep their original relative links and anchors. Ukrainian pages mirror the same directory structure and link targets, with explicit English-compatible anchors so cross-page `#` links keep working. Updated the repository links that pointed into `docs/` in `ai.md`, `README.md`, `web/index.html`, `packaging/linux/README.md`, `infrastructure/README.md`, and `apps/desktop/README.md`. Historical entries in `changes.md` and `task.md` are intentionally left in their original form.

Files changed: `README.md`, new `README.ua.md`, new `docs/README.md`, `docs/en/**` (moved from `docs/`), `docs/ua/**` (new), `ai.md`, `web/index.html`, `packaging/linux/README.md`, `infrastructure/README.md`, `apps/desktop/README.md`, `changes.md`.

Validation: [OK] 58 Markdown files checked for relative links; [OK] every `#` fragment link resolves in both languages (Ukrainian pages carry explicit English-compatible anchors); [OK] language switchers present on all 20 English and all 20 Ukrainian documentation pages; [OK] `git diff --check`.

[200 OK] Landed the desktop E2EE envelope integration (issues #6/#19, PR #21):

PR #7 was superseded by an upstream branch on `main`. Native builds now expose RFC 9180 HPKE with X25519/HKDF-SHA256/AES-256-GCM, Ed25519-signed versioned envelopes, separate X25519 key lifecycle, recipient trust states, and fail-closed open/seal paths. Private signing and encryption keys live in the OS keychain; SQLite holds only public material. The architecture, threat model, and explicit non-claims are documented in `docs/security/e2ee.md`.

The user guide now explains that envelope primitives are a protocol preview: compose/send, server relay, and attachments do not yet use them, so 0.4.0 mail must not be treated as end-to-end encrypted.

Files changed: `packages/crypto/{Cargo.toml,src/lib.rs}`, `apps/desktop/src-tauri/{Cargo.toml,src/crypto.rs,src/keys.rs,src/lib.rs,src/secrets.rs}`, desktop crypto/security services and Security UI, `.github/workflows/rust.yml`, `docs/crypto/README.md`, `docs/security.md`, `docs/security/e2ee.md`, `docs/user-guide.md`, and `changes.md`.

Validation: [OK] `Core crates (Linux)` and `Desktop shell (Windows)` passed on PR head and after merge; [OK] cryptographic unit, negative, and proptest coverage for envelope and malformed-input paths; [OK] `git diff --check`. The trust-state regression that re-verified revoked contacts was fixed before merge.

[200 OK] Published Linux release assets and aligned the public copy with 0.4.0:

Enabled `ELYRA_LINUX_PUBLISH_RELEASE`, re-ran the Linux release workflow, and attached stable plus versioned AppImage/.deb assets with SHA-256 sidecars to v0.4.0. Updated the website, README, Linux guide and packaging README so they describe Linux downloads as published with each tagged release instead of merely opt-in.

[200 OK] Implemented Phase 4 — Reliability & User Experience (GitHub issue #5) for 0.4.0:

Diagnostics now write redacted events to SQLite (`reporting.rs`) with a 500-event/30-day cap, toggles for local logging and the optional crash-reporting preference, and a JSON export that includes app/database diagnostics. No telemetry endpoint is configured, so nothing is uploaded automatically. The frontend records global `error`/`unhandledrejection` events and exposes the log under Settings → Diagnostics & privacy.

Advanced search (`search.rs`) adds parameterized SQLite filters for from/to/subject, folder, date range, priority, security verdict, reputation, attachments and importance. The desktop UI exposes it through an Advanced panel with labelled controls, and the browser preview implements the same command shape with `localStorage`.

Offline support (`sync.rs`) adds a durable SQLite outbox, recipient validation, retry/discard, a blocked state after five failures, work-offline mode and a header sync-status badge. `flush_outgoing_queue` reuses the existing `send_email` path on a background thread, redacts stored errors and skips sends while offline.

Accessibility improvements add a skip link, focus-visible rings, higher-contrast handling, `aria-live` status regions, labelled filter controls and a reusable `confirmAction()` dialog with focus trapping and restore. All ten `window.confirm` call sites were replaced. A global error boundary saves unexpected failures to the local log and shows a single warning.

Bumped all authoritative version files, lockfile entries and UI fallback strings to 0.4.0; added Rust changelog entries, refreshed `README.md`, `task.md`, `web/index.html`, `docs/user-guide.md`, `docs/troubleshooting.md`, `docs/reference/tauri-commands.md`, `docs/reference/configuration.md` and `docs/README.md` for the new behavior.

Files changed: `Cargo.toml`, `Cargo.lock`, `package.json`, `apps/desktop/package.json`, `apps/desktop/package-lock.json`, `apps/launcher/Cargo.toml`, `apps/desktop/src-tauri/{Cargo.toml,Cargo.lock,tauri.conf.json}`, new `reporting.rs`/`search.rs`/`sync.rs`, `lib.rs`, `mailbox.rs`, `diagnostics.rs`, desktop `index.html`, `main.js`, `tauri.js`, `styles.css`, `web/index.html`, and the documentation/README/task/changes files listed above.

Validation: [OK] `node --check` for `main.js`, `services/tauri.js` and `web/app.js`; [OK] `rustfmt --check` for the three new Rust modules; [OK] JSON parse for version-bearing config files; [OK] `git diff --check`. Local Rust compilation is blocked by the missing MSVC `link.exe`; GitHub Actions validates the desktop build.

[200 OK] Refreshed the public website and README for the shipped 0.3.0 feature set:

The marketing page now presents Windows and Linux as first-class targets: the heading, description and three steps sit above two equal side-by-side download cards with current MSI/NSIS/AppImage/.deb assets and checksums. It includes signed-update and launcher/uninstall FAQ answers, and a release grid that reflects Phase 3 instead of repeating the server deploy card. The Windows update copy is explicit that a signed `latest.json` is published only when the maintainer configures the signing secret. Small CSS polish adds card hover states and a text link treatment.

`README.md` was rewritten around the current repository: cross-platform feature table, download and checksum inventory, launcher/update/uninstall behavior, Windows and Linux build commands, database test opt-in, release workflow overview, local data paths for both platforms, and a status section marking Phase 3 complete. `docs/desktop-updates.md` no longer claims that local builds emit Linux bundles; the Linux workflow builds them explicitly.

Files changed: `README.md`, `web/index.html`, `web/styles.css`, `docs/desktop-updates.md`, `changes.md`.

Validation: [OK] `git diff --check`; [OK] HTML tag/structure sanity check; [OK] CSS brace balance; [OK] local Markdown links. GitHub Pages is redeployed from `web/**` by the existing workflow.

[FIX] Restored CI builds after the Phase 3 commit:

The Windows desktop build failed because `updates.rs` referenced `storage::connection` without the `crate::` prefix and used `String(value)` as a function call; both are corrected, and the now-unused `Manager` import was removed. The server tests failed because sqlx 0.8 exposes `acquire_timeout` on `PgPoolOptions`, not `connect_timeout`; both the API test helper and the database integration test now use `acquire_timeout`. The unused `put` re-export was removed from the Axum routing import, and the desktop bundle targets were limited to `msi`/`nsis` so Windows CI does not attempt Linux bundles; the Linux workflow continues to build AppImage and .deb explicitly with `--bundles appimage deb`.

Files changed: `apps/desktop/src-tauri/src/updates.rs`, `apps/desktop/src-tauri/tauri.conf.json`, `server/src/api.rs`, `server/tests/database_integration.rs`, `changes.md`.

Validation: [OK] `git diff --check`; [OK] JSON parse for `tauri.conf.json`; [OK] local Markdown links. Rust compilation and desktop packaging are validated by GitHub Actions.

[200 OK] Added automatic Windows application updates (Phase 3, GitHub issue #11):

Added `tauri-plugin-updater` with the Tauri/minisign public key embedded as a Rust constant and an empty configuration placeholder overridden at runtime. Settings → Updates now shows the current and latest versions, release date, notes, last check, target, and status; it supports manual checks, download and verification progress, direct install, and preferences for automatic checks and notifications. Update results and preferences persist in SQLite, while browser preview uses localStorage with a safe simulated up-to-date result.

The Windows release workflow signs the MSI and NSIS installers when `TAURI_SIGNING_PRIVATE_KEY` is configured, writes `.sig` and SHA-256 sidecars, and publishes `latest.json` with absolute HTTPS asset URLs and both Windows bundle keys. `requireSignedVersion` is enabled so the signed version must match the announced manifest version. Unsigned releases still publish, but skip signing and `latest.json` with a warning. A failed download, signature check, or install leaves the existing installation untouched; on Windows the app exits when the verified installer starts.

Files changed: `Cargo.toml`, `tauri.conf.json`, `capabilities/default.json`, `lib.rs`, `updates.rs`, `index.html`, `main.js`, `tauri.js`, `styles.css`, `.github/workflows/release.yml`, `docs/desktop-updates.md`, `docs/reference/tauri-commands.md`, `docs/README.md`, `docs/development.md`, `README.md`, `task.md`.

Validation: [OK] `node --check` for `main.js` and `tauri.js`; [OK] JSON parse for `tauri.conf.json`, `capabilities/default.json`, `package.json`, and root `package.json`; [OK] YAML parse for `release.yml`, `rust.yml` and the Linux workflow; [OK] Tauri CLI keypair generation and test signing succeeded; [OK] `git diff --check`; Rust compilation and the Windows desktop build run in GitHub Actions because no local Rust toolchain is available.

[200 OK] Added MIT licensing across the repository:

Added a root `LICENSE` file with the standard MIT text
(`Copyright (c) 2026 Elyra contributors`) and declared `MIT` in every
manifest: the root `package.json`, `apps/desktop/package.json`,
`packages/types/package.json`, `packages/ui/package.json`, and
`apps/desktop/src-tauri/Cargo.toml` (via `license.workspace = true`). The
workspace license in `Cargo.toml` was already `MIT`. The README license badge,
License section, and footer now link to `LICENSE`, and `docs/README.md` lists it
among the related top-level files.

Files changed: `LICENSE`, `README.md`, `changes.md`, `docs/README.md`,
`package.json`, `apps/desktop/package.json`, `packages/types/package.json`,
`packages/ui/package.json`, `apps/desktop/src-tauri/Cargo.toml`.

Validation: [OK] every edited `package.json` parses as JSON; [OK] `LICENSE`
matches the canonical MIT text; [OK] README local links resolve;
[OK] `git diff --check`.

[200 OK] Refreshed the repository README:

Rebuilt the project landing page with a centered brand header, release, build,
website, platform, stack, and license badges, a concise feature grid, a security
overview, download and build instructions, an architecture diagram, a project
layout map, documentation links, and an honest status and roadmap section. The
completed Phase 1 and Phase 2 security work is described as available on `main`
for the next release.

Validation: [OK] every local README link resolves; HTML blocks balanced;
`git diff --check` clean.

[200 OK] Added attachment security scanning with optional ClamAV and VirusTotal (Phase 2, GitHub issue #8):

Added `attachments.rs` with local attachment analysis that inspects the real
file bytes instead of trusting the sender's file name or MIME type. It detects
executables, scripts, disk images, macro-enabled Office files, archives, HTML,
and SVG, flags double extensions and bidirectional-override tricks, and notices
when the detected content type contradicts the declared one. Every attachment
now stores `sha256`, `detected_mime`, `kind`, `risk`, `score`, `reasons`,
`content_available`, `scan_source`, `scanned_at`, and `consent_required`.

Local analysis always runs at import and on demand. ClamAV is optional and only
runs when enabled in Settings; VirusTotal file analysis is never automatic and
requires both a stored API key and explicit per-file consent. Attachments are
never executed or opened by Elyra, and uploads are size-limited. The reader
shows a risk card for each file with its detected type, source, reasons, scan,
consent-based VirusTotal, and guarded download actions. Shield now reuses the
stored attachment risk so risky files raise the message score. Settings includes
an **Attachment security** section for automatic scanning, ClamAV, the ClamAV
command path, VirusTotal uploads, and the maximum scan size, plus a rescan
action. Browser preview mirrors local classification with `localStorage` and
rejects uploads or downloads.

Files changed: `attachments.rs`, `mailbox.rs`, `providers.rs`, `shield.rs`,
`lib.rs`, `threats.rs`, `Cargo.toml`, `index.html`, `main.js`, `tauri.js`,
`styles.css`, `task.md`, `docs/user-guide.md`, `docs/security.md`,
`docs/reference/tauri-commands.md`, `docs/reference/configuration.md`.

Validation: [OK] `node --check` for `main.js`, `tauri.js`, `security.js`,
`SecurityPage.js`, `crypto.js`, `account.js`, and `CryptoCard.js`; [OK] CSS
braces balanced (587/587); [OK] fallback attachment checks with `node`; [OK]
`git diff --check`; Rust compilation and the Windows desktop build run in GitHub
Actions because no local Rust toolchain is available.

[200 OK] Fixed browser-safe preview mode and local-only fallback flows:

Added stable relative asset and module loading for browser preview sessions, plus a desktop/runtime fallback that keeps local storage, message sending, and encryption checks usable without Tauri.
Validation: [OK] browser preview loads with relative assets; JS syntax check passed.

[200 OK] Built Elyra’s desktop inbox prototype:

Replaced Tauri starter screen with privacy-focused inbox UI.
Added realistic local test emails, search, mailbox filters, starred messages, refresh interaction.
Added connected accounts panel with OAuth placeholder actions.
Added visible Changes tab for roadmap tracking.
Added responsive styling and privacy preview messaging.
Files changed: index.html, main.js, styles.css

Validation: [OK] No editor diagnostics; JavaScript syntax check passed; Tauri CLI 2.12.0 verified.

[200 OK] Added local mailbox and account-management UI:

Added Spam and Trash folders with dedicated test messages.
Added Profile panel with account statistics and privacy status.
Added Settings panel with display name, theme, local-only preview, notification toggles, and local save feedback.
Connected the profile, settings, account, and OAuth placeholder controls to the new views.

Validation: [OK] No editor diagnostics; JavaScript syntax check passed.

[200 OK] Implemented the next roadmap UI slice:

Added a full local message viewer with text body rendering, safe inline-image preview state, attachment card, reply/forward controls, starring, and move-to-trash action.
Added Spam and Trash management behavior for local test messages.
Expanded Settings with Light, Dark, Midnight, and OLED theme switching.
Added custom Elyra domain handling in Profile and Settings with the `alex@elyra.com` handle.
Added viewer close behavior when navigating between mailbox views.

Validation: [OK] No editor diagnostics; JavaScript syntax check passed.

[200 OK] Added the first local backend foundation:

Added a Rust/Tauri SQLite database at the platform app-local data directory.
Added schema tables for accounts, folders, emails, contacts, and settings.
Added Tauri commands for storage initialization, email caching, email listing, and local settings updates.

Validation: [OK] `cargo check --target-dir target-validation` passed.

[200 OK] Stabilized the local desktop experience:

Added safe HTML escaping for rendered message content.
Unified runtime asset URLs and fixed attachment/action icon loading.
Persisted local theme and display-name settings across app launches.
Improved narrow-window responsive behavior for the inbox and message viewer.
Formatted the Rust storage module and revalidated the Tauri backend.

Validation: [OK] JavaScript syntax check and `cargo check --target-dir target-validation` passed.

[200 OK] Added architecture documentation markers:

Added one `ARCHITECTURE.md` file to every source, documentation, package, server, and infrastructure directory.
Excluded generated and dependency directories such as `.git`, `node_modules`, `target`, and `target-validation`.

Validation: [OK] 30 architecture files created for commit tracking.

[200 OK] Added reproducible desktop build commands and completed the local mailbox slice:

Added root and desktop npm scripts for JavaScript checks and Tauri production builds.
Added missing SQLite folders used by the visible Spaces navigation.
Made sent-mail listing safe before the first send and display successful sent records in the Sent mailbox.
Enabled starring messages directly from the inbox list.

Validation: [OK] `npm.cmd run check`; [OK] `cargo check`; [OK] Tauri release build produced the Windows MSI installer.

[200 OK] Expanded the desktop interface and interaction layer:

Added a proper compose modal with validation, sending state, local draft saving, and responsive layout.
Added toast feedback, Escape-to-close, Ctrl/Cmd+K search focus, quick All/Unread/Starred filtering, and working notification/profile actions.
Improved read/unread checkbox rendering and added visible focus states for keyboard navigation.

Validation: [OK] JavaScript syntax check; [OK] editor diagnostics; [OK] Rust check.

[200 OK] Reworked the infrastructure layer:

Replaced invalid Compose pseudo-configuration with valid development and production stacks for PostgreSQL and Redis, plus Mailpit in the dev profile.
Added healthchecks, persistent named volumes, isolated networks, production password requirements, and `.env.example`.
Replaced unsafe installation commands in the shell files with deterministic `check`, `build`, `up`, `down`, `logs`, `status`, `backup`, and `clean` commands.
Added infrastructure usage documentation.

Validation: [OK] YAML editor diagnostics; shell files reviewed. Docker and Bash binaries were unavailable in the current Windows terminal, so runtime Compose validation must be run in Docker Desktop or WSL.

[200 OK] Added modular desktop services and the first real crypto layer:

Added reusable `components`, `pages`, `hooks`, and `services` modules for Security Lab, persistent preferences, mailbox utilities, and Tauri crypto calls.
Added Rust AES-256-GCM encryption/decryption with random nonces, OS randomness, SHA-256 key fingerprints, strict key/payload validation, and unit tests.
Mounted the Security Lab into Settings; generated keys remain in memory for the session and are not written to localStorage.

Validation: [OK] frontend syntax checks; [OK] editor diagnostics; [OK] Rust crypto tests: 2 passed, 0 failed.

[200 OK] Fixed the desktop runtime loading path:

Moved browser-loaded security modules into `apps/desktop/src` and replaced unsupported bare Tauri API imports with the configured `window.__TAURI__.core.invoke` bridge.
The Tauri dev window now starts with a static frontend that can resolve every runtime module without a bundler.

Validation: [OK] editor diagnostics; [OK] `cargo check`; [OK] Tauri dev process starts.

[200 OK] Added a local security posture and audit layer:

Added Rust security controls for SQLite foreign keys, WAL journaling, secure deletion, posture checks, and bounded local audit retention.
Added `get_security_status` and `list_audit_events` Tauri commands and connected them to Security Lab with explicit unavailable/error state handling.
Documented the threat model, trust boundaries, audit limitations, and production requirements in `docs/security/ARCHITECTURE.md`.

Validation: [OK] `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --target-dir apps/desktop/src-tauri/target-validation`; JavaScript check should be rerun with the desktop npm command in a shell where `npm.cmd` resolves correctly.
[200 OK] Added reusable crypto, shared packages, and server foundation:

Added the `elyra-crypto` Rust package with AES-256-GCM authenticated encryption,
OS-random keys, zeroization, payload validation, fingerprints, and tamper
detection tests. Added `@elyra/types` contracts and `@elyra/ui` primitives.
Added the Rust server with PostgreSQL migrations, Argon2id password hashing,
JWT sessions, authenticated user endpoints, health checks, and sync cursors.

Validation: frontend syntax check passed; Rust validation was started but the
Windows Application Control policy blocked a dependency build-script executable.
[200 OK] Added optimized standalone release and website deployment:

Configured Tauri to produce Windows MSI and NSIS installers with per-user
installation and embedded WebView bootstrapper. Added a standalone public
website, Nginx reverse proxy, production API container, Docker build cache
exclusions, hardened private service networking, and a Rust Windows launcher
that downloads the MSI over HTTPS and starts `msiexec`.

Validation: Tauri JSON, Cargo metadata, Rust formatting, frontend syntax, and
git diff checks passed. Docker and Rust dependency executables are unavailable
under the current Windows Application Control policy.
[200 OK] Added account authentication and in-app notifications:

Added register/login UI with local preview sessions and Rust API integration.
Added authenticated notification delivery by recipient email, notification
inbox, unread badges, read state, validation, and PostgreSQL persistence.

Validation: frontend syntax and diagnostics passed; Rust formatting was applied.
[200 OK] Polished desktop UI and reduced frontend weight:

Removed unused Tauri starter CSS and external Google Fonts loading, added a
responsive compact layout for medium screens, improved notification badge
handling, and added a keyboard command palette with quick compose, filters,
notifications, and settings actions via Ctrl/Cmd+K.

Validation: browser command palette opened successfully; JS syntax, 
diagnostics, Tauri JSON, and diff checks passed.
[200 OK] Shipped the Rust-first 0.2.0 rebuild:

Moved mailbox behavior into a Rust SQLite engine with schema migration, demo
seeding, search, filters, stats, drafts, bulk actions, snooze, attachments,
sent-mail recording, export, and unit tests. Added a Rust cloud bridge for
registration, login, sessions, notifications, and sync while keeping access
tokens inside Rust. Added Rust diagnostics and changelog commands.

Replaced image-based icons with one inline SVG sprite using `currentColor`,
removed unused Noun Project assets, and rebuilt the desktop UI with four themes,
four accents, density options, bulk actions, a command palette, a richer reading
pane, and immediate preference persistence.

Added a Windows release workflow that builds MSI/NSIS bundles, publishes stable
asset names and SHA-256 checksums, and rewrote the portable launcher with MSI
magic validation, checksum verification, install/update/uninstall flows. Rebuilt
the public website and corrected installer scope and data-path documentation.

Validation: [OK] `npm.cmd --prefix apps/desktop run check`; [OK] all inline icon
names and static selectors cross-checked; [OK] workflow JSON/YAML reviewed.
Rust compilation could not run locally because the Rust toolchain and MSVC build
tools are unavailable in this environment; CI now tests the non-Tauri crates on
Linux and checks the Tauri crate on Windows.

[200 OK] Hardened the 0.2.0 release follow-up:

Moved the SQLite database to the app-local identifier directory
(`%LOCALAPPDATA%\com.elyra.desktop\elyra.sqlite3`) so it no longer shares the
NSIS per-user install folder and the installer's delete-app-data option removes
it. Marked blocking cloud and SMTP commands as async so network work cannot
freeze the webview, switched SMTP TLS from `tokio1-rustls-tls` to the blocking
`rustls-tls` backend, normalized mirrored cloud profiles to camelCase, and
corrected the data paths in the website, README and architecture docs. Added
SmartScreen guidance and a SHA-256 verification link to the download page.

Validation: [OK] `npm.cmd --prefix apps/desktop run check`; [OK] node syntax
checks for the website and service modules; [OK] HTML tag-balance and anchor
checks; [OK] Rust SQL placeholder, command argument and Tauri async-command
review.

[200 OK] Added OS keychain secret storage and IMAP provider sync (0.3.0):

Moved Elyra Cloud sessions and IMAP/SMTP passwords from SQLite to the Windows
Credential Manager through keyring-rs; legacy settings.cloud_session rows
migrate to the keychain on first read and are then deleted. Added the secrets
module plus the providers module for account CRUD, provider presets, IMAP and
SMTP connection tests, and INBOX sync with local read/starred state preserved.
Extended send_email to use a selected account's SMTP transport and keychain
password, with the existing environment variables as fallback. Added dynamic
account UI, an add/edit account modal with presets, per-account and sync-all
actions, compose account selection, keychain diagnostics, and browser-preview
fallbacks for every new command. Bumped the workspace, desktop, launcher, and
website version to 0.3.0.

Validation: [OK] `npm.cmd --prefix apps/desktop run check`; [OK] node syntax
checks for main.js, tauri.js, and account.js; [OK] HTML tag-balance and
selector review; [OK] Rust API review against keyring, imap, mail-parser and
lettre docs. Rust compilation runs in GitHub Actions because the local Rust
toolchain and MSVC build tools are unavailable.

[200 OK] Added first-run registration, server mail relay, and server deployment (0.3.0):

The desktop app now shows a registration onboarding modal on first launch unless
the user chooses Continue offline; the auth modal also accepts a configurable
server URL, stored in SQLite `settings.api_url` and editable later under
Settings → Elyra Cloud. The Rust cloud bridge resolves the API base from
`ELYRA_API_URL`, the stored setting, or the compile-time
`ELYRA_DEFAULT_API_URL`. Added the server-side SMTP relay (`lettre`) with
`GET /v1/mail/status` and `POST /v1/mail/send`; `send_email` falls back to it
when no local account or `ELYRA_SMTP_*` environment is configured, so registered
users can write to any external address. Added the production deployment path:
`.env.prod.example`, `deploy.sh` with build/backup/health checks, an optional
Caddy HTTPS profile, a GitHub Actions SSH deploy workflow gated by
`ELYRA_DEPLOY_ENABLED`, and `docs/deploy/SERVER.md`. Updated the server and
infrastructure READMEs, `.gitignore`, and the release workflow's
`ELYRA_DEFAULT_API_URL` build variable.

Validation: [OK] `npm.cmd --prefix apps/desktop run check`; [OK] node syntax
checks for main.js, tauri.js, and account.js; [OK] `docker compose config`
review for the production, development, and build files; [OK] HTML
tag-balance and selector review; [OK] Rust mail relay, cloud relay, and send
fallback review; [OK] GitHub Actions Rust workflow green (crypto/server/launcher
tests on Linux and the Windows desktop build); [OK] v0.3.0 release published
with the MSI, NSIS setup and launcher assets. The first CI run caught three
desktop compile errors (keychain helper visibility, `ZeroCopy` iteration, and an
owned `AppHandle`), all fixed in `ae1c226` before the tag. Rust compilation
still runs only in GitHub Actions because the local Rust toolchain and MSVC
build tools are unavailable.

[200 OK] Published the complete project documentation set:

Added `docs/README.md` as the documentation index and a structured set of
pages: `getting-started.md`, `user-guide.md`, `architecture.md`, `server.md`,
`security.md`, `development.md`, `deployment.md`, `troubleshooting.md`,
`reference/configuration.md`, and `reference/tauri-commands.md`. Documented the
shipped 0.3.0 behavior rather than the intended stack: static HTML/CSS/vanilla
JS frontend, SQLite mailbox schema, keychain entries, IMAP INBOX sync,
per-account and relay sending, server routes and error codes, PostgreSQL schema,
deployment topology, and every registered Tauri command with arguments and
return shapes. Replaced the duplicated `docs/ARCHITECTURE.md` content with a
documentation map, linked the set from `README.md`, and corrected `ai.md` so its
UI and directory claims match the repository. Added the troubleshooting guide
referenced by the other pages.

Validation: [OK] every internal documentation link checked against the files on
disk; [OK] command list compared with `apps/desktop/src-tauri/src/lib.rs`; [OK]
server routes and limits compared with `server/src/api.rs`; [OK] local schema
compared with `storage.rs`, `mailbox.rs`, `providers.rs`, and `security.rs`;
[OK] code fences and Markdown tables reviewed; [OK] `git diff --check` clean.

[200 OK] Implemented the security milestone from GitHub issues #1–#4:

Added `threats.rs` for URL extraction from message text and HTML anchors,
VirusTotal and Google Safe Browsing lookups with the user's own API keys, a
SQLite verdict cache (24 hours for known verdicts, 1 hour for unknown), a
16-second VirusTotal request throttle, and per-provider failure reporting so a
provider outage never blocks the mailbox. Added `shield.rs` for local phishing
and social-engineering detection: brand and lookalike-domain checks, punycode
detection, urgency and credential-request language, dangerous attachments, and
visible-link versus destination mismatches. Shield scores messages as Safe,
Suspicious, or Malicious, stores the unified result, exposes alerts and a
summary, and supports false-positive reporting. Local checks run when IMAP mail
is imported; external link checks are deferred until a message is opened.

Added `integrations.rs` for bring-your-own-key management. VirusTotal and Google
Safe Browsing keys are validated before enabling, stored in the OS keychain as
`integration-<provider>`, and never returned to the webview; SQLite records only
the enabled flag, status, last check, and error. Added `keys.rs` for Ed25519
identity keys: private material is written only to the OS keychain as
`crypto-key-<id>`, public keys and fingerprints live in SQLite, and the UI can
generate, rotate, revoke, export, and import keys plus store contact public
keys. Added `external_scanning` as a local setting that disables every external
provider call.

Rebuilt the Security settings page with the Shield summary, integration cards,
external-scanning toggle, alerts, identity-key lifecycle, contact-key import,
and audit events. Added per-row Shield flags, a viewer threat banner with link
verdicts, and false-positive reporting to the message viewer. Added
browser-preview fallbacks that keep integration secrets in memory only and run
local-only Shield heuristics.

Validation: [OK] `node --check` for `main.js`, `tauri.js`, `SecurityPage.js`,
and `security.js`; [OK] `git diff --check`; Rust compilation and the Windows
desktop build run in GitHub Actions because no local Rust toolchain is
available.

[200 OK] Added message importance and priority (Phase 2, GitHub issue #5):

Added `priority.rs` with deterministic local suggestions for Low, Normal, High,
and Urgent priority. Suggestions run when demo or IMAP mail is imported, record
`priority_source = "auto"` plus a short reason, and can conservatively mark
obvious important mail. Manual importance and priority changes set
`priority_source = "manual"` and are never overwritten. Added `is_important`,
`priority`, `priority_source`, and `priority_reason` to the message schema with a
migration that preserves the existing Important label. Added `auto_priority` and
`priority_default` settings, an `important` mailbox and quick filters for
important, high, and urgent mail, plus the `refresh_priority_suggestions`
command.

The inbox now shows importance flags and priority pills, the reader has an
importance toggle, a priority selector with its reason, and Settings includes
automatic-suggestion controls and a refresh action. Bulk actions can mark
messages important or not important. Browser preview mirrors the same behavior
with `localStorage`.

Files changed: `mailbox.rs`, `providers.rs`, `priority.rs`, `lib.rs`, `main.js`,
`index.html`, `styles.css`, `tauri.js`, `task.md`, `docs/user-guide.md`,
`docs/reference/tauri-commands.md`, `docs/reference/configuration.md`.

Validation: [OK] `node --check` for `main.js` and `tauri.js`; [OK] CSS braces
balanced (525/525); [OK] `git diff --check`; Rust compilation and the Windows
desktop build run in GitHub Actions because no local Rust toolchain is
available.

[200 OK] Added sender and domain blocking plus a trusted allowlist (Phase 2, GitHub issue #6):

Added `senders.rs` with local block and allow rules for individual addresses and
whole domains. Rules are stored in the `sender_rules` table with a unique
`(kind, scope, value)` key. Allow rules always win, so a trusted address or
domain is never filtered even when a broader block rule matches. Incoming IMAP
mail and demo messages are evaluated at import time. Blocked mail moves to Spam
or Trash according to the new `blocked_sender_action` setting, and the matching
rule is stored in `emails.blocked_by` as `address:<value>` or `domain:<value>`.
Removing a rule or adding an allow rule restores auto-filtered messages to the
Inbox, while manual folder moves clear `blocked_by` so they are never restored.

The inbox and reader now show a **Blocked** chip with the matching address or
domain. Settings includes a **Senders & domains** section for adding block and
allow rules, deleting them, choosing the blocked-mail destination, and applying
rules on demand. Browser preview mirrors the same behavior with `localStorage`
and `sender-rules-v1`.

Files changed: `senders.rs`, `mailbox.rs`, `providers.rs`, `lib.rs`, `main.js`,
`index.html`, `styles.css`, `tauri.js`, `task.md`, `docs/user-guide.md`,
`docs/reference/tauri-commands.md`, `docs/reference/configuration.md`.

Validation: [OK] `node --check` for `main.js` and `tauri.js`; [OK] CSS braces
balanced (536/536); [OK] `git diff --check`; Rust compilation and the Windows
desktop build run in GitHub Actions because no local Rust toolchain is
available.

[200 OK] Added sender and domain reputation with authentication results (Phase 2, GitHub issue #7):

Added `reputation.rs` with a local Trusted, Neutral, Suspicious, and Malicious
classification for the sender domain of each message. Scores combine the
allowlist and blocklist, official brand domains, brand impersonation and
punycode checks, SPF, DKIM, and DMARC outcomes, and any threat-intelligence
verdicts already cached by Shield. Unknown domains start at Neutral and are
never treated as malicious without evidence. The IMAP importer now parses
`Authentication-Results` and `Received-SPF` from the message header block into
`emails.auth_results`; body text cannot spoof those results. The new
`domain_reputation` cache is keyed by domain, and `reputation_feedback` records
reports.

The reader shows a reputation card with the classification, sender domain,
SPF/DKIM/DMARC badges, reasons, refresh, and **Report incorrect assessment**.
Reporting neutralizes the assessment until new intelligence exceeds the
dismissed score. The Security view can refresh every sender domain, and Shield
refreshes a message's reputation after an external scan. Browser preview mirrors
the same behavior with `localStorage` and `reputation-v1`.

Files changed: `reputation.rs`, `senders.rs`, `shield.rs`, `mailbox.rs`,
`providers.rs`, `lib.rs`, `main.js`, `SecurityPage.js`, `security.js`,
`tauri.js`, `styles.css`, `task.md`, `docs/user-guide.md`, `docs/security.md`,
`docs/reference/tauri-commands.md`.

Validation: [OK] `node --check` for `main.js`, `tauri.js`, `security.js`, and
`SecurityPage.js`; [OK] CSS braces balanced (571/571); [OK] fallback reputation
checks with `node`; [OK] `git diff --check`; Rust compilation and the Windows
desktop build run in GitHub Actions because no local Rust toolchain is
available. Also fixed a borrow-checker error in the Issue #6 `load_rules` query
that the Windows CI build surfaced.

[200 OK] Rebuilt the launcher download and uninstall flows:

The launcher now downloads through a `.part` file, resumes interrupted transfers
with HTTP Range requests, retries temporary failures with backoff, and promotes
the file to the final MSI name only after verification. A published
`<url>.sha256` sidecar is fetched before the transfer; `--sha256` and
`--require-checksum` cover mirrors without one, and a verified cached MSI is
reused. Progress shows percentage, transferred bytes and speed. Plain HTTP is
rejected unless `--allow-insecure-http` is passed, with localhost mirrors
allowed for local testing.

New commands and flags: `download` / `--download-only`, `cleanup`, `--retries`,
`--dry-run`, and `--cleanup`. Uninstall remains non-destructive by default but
now accepts `--remove-data` (or `--purge`) to delete the local data folder and
Elyra entries in Windows Credential Manager, `--backup-data <folder>` to copy
database files first, `--product-code <GUID>` for a specific registered product,
and `--dry-run` to preview the actions. The built-in help, getting-started,
troubleshooting, and configuration docs describe every flag.

Files changed: `apps/launcher/src/main.rs`, `docs/getting-started.md`,
`docs/troubleshooting.md`, `docs/reference/configuration.md`.

Validation: [OK] reviewed parse/download/uninstall paths and constructor flags;
[OK] `git diff --check`. Rust compilation and tests run in GitHub Actions
because no local Rust toolchain is available.

[200 OK] Added Linux package distribution support (Phase 3, GitHub issue #12):

Added `.github/workflows/linux-release.yml` to build Tauri AppImage and .deb
bundles on `ubuntu-latest` for every `v*` tag and manual dispatch, with Tauri
v2 Linux system dependencies, optional signing secrets, stable and versioned
asset names, SHA-256 checksums, and artifact upload. Publishing the Linux
assets to the GitHub Release is opt-in via `ELYRA_LINUX_PUBLISH_RELEASE`.

Added `packaging/linux/` with an AUR-style `PKGBUILD` that verifies the
published `.sha256` before installing the AppImage to `/opt/elyra`, a desktop
entry, a 256x256 hicolor icon, a refresh script, and a README. Added
`docs/linux.md` with install, dependency, source-build, update/uninstall,
troubleshooting, and Flatpak investigation notes (Flatpak not shipped). Linked
the new assets and guide from `README.md` and the website download section.

Files changed: `.github/workflows/linux-release.yml`, `docs/linux.md`,
`packaging/linux/PKGBUILD`, `packaging/linux/elyra.desktop`,
`packaging/linux/elyra.png`, `packaging/linux/copy-icon.sh`,
`packaging/linux/README.md`, `README.md`, `web/index.html`, `web/styles.css`.

Validation: [OK] YAML parsed with PyYAML; [OK] `bash -n` on all workflow run
blocks and the PKGBUILD; [OK] `sh -n` on `copy-icon.sh`; [OK] simulated
checksum verification (match accepted, mismatch rejected) and asset collection
(stables + versioned names + checksums); [OK] relative links and whitespace
checks. The AppImage/.deb builds are validated in GitHub Actions because no
local Rust toolchain is available.

[200 OK] Added automated server tests and production verification docs (Phase 3, GitHub issues #9 and #10):

Added pure Rust tests for Argon2id hashing, JWT expiry/secret isolation, SMTP
config normalization, disabled-relay fail-closed behavior, API validation,
bearer-header parsing and error status mapping. Added database-backed API tests
covering register/login, sync cursors, notification privacy/read ownership and
unconfigured mail; they skip gracefully without PostgreSQL and use a shared
advisory lock to avoid migration races. Added `server/tests/database_integration.rs`
for schema idempotency, uniqueness, upserts and cascade deletes. Forwarded
`ELYRA_ACCESS_TOKEN_TTL_HOURS` through production Compose, changed backups to
`pg_dump --clean --if-exists`, and documented a safe restore with
`ON_ERROR_STOP=1`. Added `docs/deploy/VERIFY.md` with smoke tests, HTTPS checks,
restart persistence, backup/restore drill and sign-off, plus explicit
documentation that custom domains need no source edits.

Files changed: `server/src/auth.rs`, `server/src/mailer.rs`, `server/src/api.rs`,
`server/tests/database_integration.rs`, `infrastructure/deployment/docker-compose.prod.yml`,
`infrastructure/deployment/.env.prod.example`, `infrastructure/deployment/deploy.sh`,
`docs/deploy/VERIFY.md`, `docs/deploy/SERVER.md`, `docs/deployment.md`,
`docs/development.md`, `docs/server.md`, `docs/README.md`, `docs/ARCHITECTURE.md`,
`docs/reference/configuration.md`, `docs/getting-started.md`,
`docs/troubleshooting.md`.

Validation: [OK] `git diff --check`; [OK] Compose YAML parses; [OK] local Markdown
links resolve; [OK] Linux packaging doc additions included. [OK] Rust tests are
intended for CI: no local toolchain is available, so `cargo test -p elyra-server`
was not executed here.


[200 OK] Implemented GitHub issue #57 (authenticated WebSocket live updates) and
issue #12 (consent-gated crash reporting backend):

Server live updates: added `server/src/events.rs` with a per-user `broadcast`
event hub and the `{ "type", "at", "data" }` envelope. `GET /v1/events/ws`
authenticates with `Authorization: Bearer` (with a documented `?token=`
fallback), sends a `ready` frame containing the token expiry, pings every 30
seconds, forwards only the subscriber's events, emits `resync` when a client
lags behind the ring buffer, and closes with application code `4001` when the
token expires. Published `notification.created`, `notification.read`,
`sync.cursor.updated` and `mail.sent`. Added `AuthService::verify_claims` so the
socket can close exactly when the REST API would reject the token, enabled axum
`ws` and tokio `sync`/`time`, and limited inbound frames to 64 KiB.

Server crash reports: added `server/src/reports.rs` and a `crash_reports` table
with an index on `(user_id, received_at)`. Uploads are authenticated, scoped to
`user_id`, re-redacted on the server with pre-compiled regular expressions,
capped at 200 events, 128-character identifiers and 64 KiB after redaction, and
rate limited to 10 reports per user per hour (`429 rate_limited`). Added
`POST /v1/reports`, `GET /v1/reports` (up to 50, newest first) and
`DELETE /v1/reports/:id` (owner only).

Desktop: added `cloud_events_start`/`cloud_events_stop` backed by a blocking
`tungstenite` worker in a dedicated thread. The worker reconnects with
exponential backoff (1-30 s, reset only after a healthy connection), notices
sign-out through a generation counter, forwards server pings as `stream.alive`,
and clears the stored session when the server closes with `4001`. The webview
starts the stream on boot and after login, stops it on sign-out, refreshes
notifications/cursor/mail state on each event, and falls back to 15-second
polling when the stream is down or silent for 75 seconds. Added the per-device
crash-report id, report builder, review-before-send modal with the exact
payload, upload/list/delete commands, uploaded-report list with per-row delete,
and settings gating: uploads stay off by default and need an explicit
confirmation. Added browser-preview fallbacks for every new command.

Deployment: `/api/` in `infrastructure/web/nginx.conf` now forwards the
WebSocket `Upgrade`/`Connection` headers (via a `map`) and uses a 300-second
read timeout so the live stream works through the bundled Caddy and nginx stack.

Docs: documented the event envelope, event types, heartbeat, `resync` and close
code in `docs/en|ua/server.md`; crash-report shape, limits, retention, deletion
and opt-out in the server guide; live-update behavior and the crash-report
review flow in both user guides; and the new authorization/validation controls
and threats in both security guides.

Files changed: `server/src/events.rs`, `server/src/reports.rs`,
`server/src/api.rs`, `server/src/auth.rs`, `server/src/database.rs`,
`server/src/main.rs`, `server/Cargo.toml`, `Cargo.lock`,
`infrastructure/web/nginx.conf`, `apps/desktop/src-tauri/Cargo.toml`,
`apps/desktop/src-tauri/src/cloud.rs`,
`apps/desktop/src-tauri/src/reporting.rs`,
`apps/desktop/src-tauri/src/lib.rs`, `apps/desktop/src/main.js`,
`apps/desktop/src/services/tauri.js`, `apps/desktop/src/index.html`,
`apps/desktop/src/styles.css`, `docs/en/server.md`, `docs/ua/server.md`,
`docs/en/user-guide.md`, `docs/ua/user-guide.md`, `docs/en/security.md`,
`docs/ua/security.md`, `changes.md`.

Validation: [OK] `cargo check -p elyra-server --all-targets` and
`cargo check -p tauri-app --all-targets` (x86_64-pc-windows-gnu); [OK]
`cargo test -p elyra-server` (19 unit tests plus the database integration
suite); [OK] `rustfmt --check` on every changed Rust file; [OK] `node --check`
for `main.js` and `tauri.js`. A full `cargo test -p tauri-app` link is not
possible with GNU ld (`export ordinal too large` on the Tauri cdylib), so the
desktop crate is verified with `cargo check`; the release workflow builds it
with MSVC.

[200 OK] Refreshed the architecture references for 0.5.1:

Updated `ai.md` so the stack lists REST plus authenticated WebSocket live events
instead of "WebSocket planned, not implemented", added `server/src/events.rs`
and `server/src/reports.rs` to the project layout, bumped the layout/version
references to 0.5.1, and extended the backend diagram with the live event
stream, crash reports, and auth coverage for both REST and WebSocket. Rewrote
the root `ARCHITECTURE.md` to document the cloud connection (REST endpoints,
the `/v1/events/ws` Rust worker, event types, polling fallback), the
consent-gated crash-report flow, the API storage boundary, and the required
WebSocket proxy headers.

Files changed: `ai.md`, `ARCHITECTURE.md`, `changes.md`.

Validation: [OK] Markdown matches the implemented server and desktop behavior;
no code changed.
