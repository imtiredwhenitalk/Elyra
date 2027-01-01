> 🌐 **English** · [Українська](../ua/security.md)

# Security and privacy

This page follows the current source tree. Installed releases can differ. The
desktop client caches provider mail locally. Hosted Mail stores messages on the
configured server. See [Hosted Mail](../../infrastructure/WORKSPACES.md) for the setup.

**Independent audit pending.** Automated tests and code review check specific
behaviors. No independent audit of Vault, E2EE or the server is claimed.

## Security goals

1. Keep provider credentials and the local mail cache on the user's device.
2. Keep secrets out of SQLite, `localStorage`, URLs, logs, and the webview.
3. Require authenticated encryption for local cryptographic operations.
4. Require TLS or STARTTLS for mail protocols.
5. Keep the server's data set minimal and scoped per user.
6. Report security state honestly instead of showing a fake pass.
7. Fail closed when configuration is invalid.

## Assets

| Asset | Where it lives | Sensitivity |
| --- | --- | --- |
| Mailbox messages and attachments | Local SQLite + filesystem | High |
| IMAP/SMTP passwords | OS keychain | Critical |
| Elyra Cloud access token | OS keychain | Critical |
| Elyra Cloud password | Server Argon2id hash | Critical |
| Local encryption check key | Memory only | High |
| Ed25519 signing and X25519 receiving private keys | OS keychain or Elyra Security Vault | Critical |
| Hosted Mail | PostgreSQL, including plaintext for ordinary mail | High |
| Integration API keys (VirusTotal, Google Safe Browsing) | OS keychain | High |
| Account metadata (hosts, addresses) | Local SQLite and server `users` | Medium |
| Notifications | Server PostgreSQL | Medium |
| Audit events | Local SQLite | Low/Medium |
| Relay SMTP credentials | Server environment | Critical |

## Trust boundaries

### Webview ↔ Rust

The webview is treated as untrusted input. It can call only the commands
registered in `apps/desktop/src-tauri/src/lib.rs`. It cannot open SQLite, read
files, access the keychain, or perform raw network requests. Rust validates
arguments and returns errors.

The desktop enables both `withGlobalTauri` and a Content Security Policy.
Rust commands must check permissions independently of the webview policy.

### Desktop ↔ OS keychain

By default, `keyring` 3 uses Windows Credential Manager or the Linux Secret
Service over D-Bus. The keychain entries below describe this default mode.

**Elyra Security Vault** is optional. In Settings, **Create and import** copies
the current workspace's credentials into a single AES-256-GCM encrypted record
in SQLite. The system originals remain accessible to the OS and can become stale.
**Create empty vault** skips those entries. Both choices switch future secret
access to the vault. There is no password reset or switch back in this version.
Use at least 12 characters. Argon2id derives the key with a random 16-byte salt,
64 MiB of memory, three passes and one lane. The vault locks at startup, on
request or five minutes after unlock. Locking blocks new secret reads and writes.
It does not close active connections, hide cached mail or encrypt the whole database.

**Save encrypted backup** writes a new `.elyravault` file to Downloads.
Keep the matching workspace database separately. **Restore missing entries**
requires the backup password and matching account IDs and key fingerprints.
It leaves existing secrets intact. A fresh vault adopts the backup password.
Restoring an old backup can reintroduce deleted credentials.

- Service: `com.elyra.desktop`
- Cloud session entry: `cloud_session`
- Mail account entry: `imap-account-<id>`
- Provider OAuth token entry: `oauth-account-<id>`
- Integration API key entry: `integration-<provider>` (`virustotal`,
  `google_safe_browsing`)
- Identity private key entry: `crypto-key-<id>`

The keychain is protected by the operating system user context. Elyra does not
add a second application-level encryption layer to keychain values.

### Desktop ↔ mail provider

- IMAP: `imap` 2.4 over `native-tls`, TLS or STARTTLS only.
- SMTP: `lettre` with rustls, TLS or STARTTLS only.
- Plaintext mail protocols are not supported.
- App passwords and OAuth 2.0 Authorization Code + PKCE are supported for IMAP.
  OAuth uses an ephemeral loopback redirect, validates `state`, and keeps tokens
  out of the webview; see [Provider OAuth](oauth.md).
- SMTP XOAUTH2 is implemented for Google/Microsoft OAuth accounts (access token
  used only as SASL secret, never logged/returned to webview). If a provider or
  tenant blocks SMTP OAuth, use an app password or the relay.

### Desktop ↔ Elyra server

- HTTPS in production.
- Bearer JWT access tokens.
- Provider passwords and private E2EE keys stay on the client.
- PostgreSQL stores Hosted Mail. Ordinary messages are readable by the operator.
  For E2EE, it stores an encrypted envelope and visible delivery metadata.
- External relay messages pass through the SMTP provider.

### Public internet ↔ server

- Caddy terminates TLS (optional profile) and forwards to Nginx.
- Nginx serves the static site and proxies `/api/` to the API container.
- PostgreSQL, Redis, and the API are on a private Docker network.
- Only the website port is published by default; with TLS, only 80/443.

## Local data protection

### SQLite

Database path: `%LOCALAPPDATA%\com.elyra.desktop\elyra.sqlite3`.

Every connection enables:

```sql
PRAGMA foreign_keys = ON;   -- relationship integrity
PRAGMA journal_mode = WAL;  -- crash safety and concurrency
PRAGMA secure_delete = ON;  -- overwrite deleted content
```

`secure_delete` reduces recoverability of deleted rows but is not full-disk
encryption. Filesystem-level access by the same OS user, backups, volume
snapshots, or forensic tools can still expose data.

### Keychain

- Cloud session and mail passwords are keychain-backed.
- The legacy `settings.cloud_session` row is migrated to the keychain on first
  read and then deleted.
- SQLite stores account metadata (host, port, username) but not passwords.
- Removing an account deletes its keychain entry.
- Signing out deletes the cloud session entry.

### Audit log

`audit_events` is a local troubleshooting log:

- Records event type, outcome, and details.
- Capped at 500 rows.
- Must never contain keys, tokens, passwords, or message bodies.
- Is not a tamper-proof or remote security log.

### HTML and content rendering

The reader displays message text, not raw HTML. Text is escaped before being
inserted into the DOM. This prevents provider-supplied HTML and scripts from
executing in the webview. Attachments are shown as metadata and risk cards;
Elyra does not open or execute attachments in the webview.

### Content Security Policy

The desktop policy lives in `apps/desktop/src-tauri/tauri.conf.json` under
`app.security.csp`. The preview meta tag in `apps/desktop/src/index.html`
shares `script-src 'self'`, `object-src 'none'`, `base-uri 'self'` and
`form-action 'none'`. Only the Tauri configuration specifies
`frame-ancestors 'none'`. The preview meta tag does not enforce that directive.

Both policies permit inline styles and HTTP/HTTPS destinations in `connect-src`,
including origins outside the configured mail providers.

When a resource is blocked, the frontend listens for
`securitypolicyviolation` and records a `csp.violation` event in **Settings →
Diagnostics** instead of failing silently. Keep the policy and the meta tag in
sync when adding a dependency, font, or network origin.

## Cryptographic controls

The desktop crypto boundary is `apps/desktop/src-tauri/src/vault/crypto.rs`, backed by
the reusable `elyra-crypto` package.

| Control | Implementation |
| --- | --- |
| Cipher | AES-256-GCM |
| Key size | 32 bytes, generated with `OsRng` |
| Nonce | 96-bit, fresh for every encryption |
| Payload | Base64 of nonce + ciphertext + authentication tag |
| Integrity | GCM authentication tag verified on decrypt |
| Fingerprint | SHA-256, display/comparison only |
| Key lifetime | Zeroized on drop in `elyra-crypto` |
| Failure behavior | Invalid key, malformed payload, wrong key, or tampered ciphertext returns an error |

Shield's Local encryption check uses a sample message and a temporary key.
Passing this check says nothing about the delivery mode of a particular email.

### Identity keys (Ed25519)

`apps/desktop/src-tauri/src/vault/keys.rs` manages local identity keys.

- Generation uses `ed25519-dalek` with OS randomness.
- The configured secret store holds the 32-byte signing key under
  `crypto-key-<id>`. SQLite stores the label, public key, SHA-256 fingerprint,
  status, and timestamps.
- The webview can export only the armored public key and can import contact
  public keys. No command returns private material.
- Rotation creates a new active key, marks the previous key `retired`, and
  deletes the previous keychain entry.
- Revocation marks the key `revoked` and deletes its keychain entry. Revocation
  is local and cannot be undone.
- Contact public keys are stored in SQLite with their fingerprints. Import
  validates the base64 payload and the Ed25519 point.
- Personal Hosted Mail uses Ed25519 signatures and X25519 recipient keys.
  Exchange public keys manually and compare fingerprints independently.
  The desktop encrypts the subject and body before submission. A missing
  verified key stops encrypted delivery without automatic plaintext retry.
  Addresses, timestamps and message sizes remain visible to the server.

### Elyra Shield and threat intelligence

`apps/desktop/src-tauri/src/shield/analyzer.rs` performs local analysis in Rust:

- Sender display-name and address checks against official brand domains,
  including punycode and lookalike normalization.
- Urgency and threatening language, credential or payment requests, dangerous
  attachment extensions, and visible-link versus destination mismatches.
- A 0–100 score maps to Safe, Suspicious, or Malicious and is stored per
  message with the reasons.
- Local analysis runs at IMAP import and when a message is first opened.
- False-positive reports are stored locally and shown in the UI.

`apps/desktop/src-tauri/src/shield/threats.rs` performs optional external checks:

- Links are extracted from plain text and HTML anchors.
- VirusTotal uses `GET /api/v3/urls/{base64url}` with the user's `x-apikey`.
- Google Safe Browsing uses `POST /v4/threatMatches:find?key=...` and batches
  URLs.
- VirusTotal requests are throttled to one every 16 seconds on the free tier.
- Verdicts are cached in SQLite for 24 hours when known and 1 hour when
  unknown.
- Provider errors, rate limits, and missing keys are reported per link; they do
  not block message display.
- `settings.external_scanning = "false"` disables all external calls. Local
  Shield checks still run.
- External providers receive the message URLs, not the message body. The URLs
  themselves can still reveal sensitive information, so leave external scanning
  off if that is a concern.

`apps/desktop/src-tauri/src/shield/reputation.rs` classifies sender domains:

- SPF, DKIM, and DMARC results are parsed from the message header block only;
  body text cannot spoof them.
- Scores combine allow and block rules, official brand domains, impersonation
  and punycode, authentication failures, and cached threat-intelligence verdicts.
- Unknown domains stay Neutral. The allowlist is always Trusted, and a report
  neutralizes a disputed assessment until new intelligence raises the score.
- Results are cached per domain in SQLite and can be refreshed on demand.

`apps/desktop/src-tauri/src/shield/attachments.rs` analyzes attachments:

- Type detection reads magic bytes and structural markers, then compares the
  result with the declared MIME type and the file extension.
- Local scoring raises risk for executables, scripts, disk images, macro-enabled
  Office files, archives, HTML and SVG, double extensions, bidirectional-override
  characters in the name, and content/declared-type mismatches.
- Local analysis runs at import and on demand. It never executes, opens, or
  previews a file.
- ClamAV is opt-in. When enabled, `clamscan` runs on a temporary copy of stored
  content; the temporary file is removed afterward. Missing or failing ClamAV is
  reported as a reason and never blocks the mailbox.
- VirusTotal file analysis is opt-in and requires a stored API key plus explicit
  per-file consent. Uploads are size-limited and share the 16-second VirusTotal
  throttle. Clean VirusTotal results never downgrade a local warning.
- Results are stored per attachment in SQLite with a SHA-256 hash, detected type,
  kind, risk, score, reasons, source, and timestamp. Shield reuses the stored
  risk when scoring a message.

### What is not encrypted

- The SQLite mailbox database is not encrypted at rest by Elyra.
- Local message bodies, subjects, and attachments are stored as SQLite data.
- Backups and exports contain plaintext message content.
- E2EE covers selected payloads. Protect database files and backups separately.

Full mailbox encryption at rest requires a key-management design and is a
future milestone.

## Server security

### Authentication

- Passwords hashed with Argon2id and random salts.
- JWT HS256 access tokens signed with `ELYRA_JWT_SECRET`.
- Secret must be at least 32 characters; the server refuses to start otherwise.
- Tokens expire after 24 hours by default.
- Server accounts still have no refresh tokens, revocation list, or password reset.
  OAuth provider sessions use provider refresh tokens and revocation.

### Authorization

- Every protected route verifies the bearer token and derives the user id from
  the token subject.
- Notifications are scoped to `recipient_id`; marking another user's
  notification returns `404`.
- `GET /v1/users/me` returns only the caller's record.
- Sync cursors are keyed by user id.
- Crash reports are scoped to `user_id`; listing and deleting another user's
  report is impossible.

### Input validation

| Input | Limit |
| --- | --- |
| Email | Contains `@`, max 320 characters |
| Password | Min 12 characters |
| Display name | Non-empty, max 120 characters |
| Notification title | Non-empty, max 160 characters |
| Notification body | Non-empty, max 4000 characters |
| Mail subject | Non-empty, max 200 characters |
| Mail body | Non-empty, max 100 000 characters |
| Crash report identifiers | Non-empty, max 128 characters each |
| Crash report events | Max 200 |
| Crash report payload | Max 64 KiB after redaction |
| Crash report rate | Max 10 per user per hour |

Crash report strings are redacted on the client and again on the server. Values
under sensitive keys such as `token`, `password`, `secret`, `authorization` and
`api_key` are replaced before storage. Uploads are disabled by default, require
a signed-in session, and always require an explicit confirmation dialog showing
the exact payload.

Database errors are logged server-side and returned as a generic
`internal_error`.

### Relay

- Opt-in through `ELYRA_SMTP_HOST`.
- Requires a valid `ELYRA_SMTP_FROM` at startup.
- Sends from the relay address with `Reply-To` set to the authenticated user.
- Does not persist the message body.
- The API limits mail submissions to 20 per authenticated user per 60 seconds per process.

### Deployment hardening

The production stack follows these defaults:

- PostgreSQL and Redis are not published.
- The API is not published.
- The website binds to `127.0.0.1` when Caddy is enabled.
- Caddy adds HSTS, `X-Content-Type-Options: nosniff`, `Referrer-Policy`, and
  removes the `Server` header.
- No production secret has a repository default; Compose fails if a required
  value is missing.
- The API container runs as UID/GID `10001`.

## Threat model

### Protected against

| Threat | Control |
| --- | --- |
| Plaintext credential storage | Keychain for cloud sessions and mail passwords |
| Accidental token exposure to the webview | Session view excludes the access token |
| Malformed or tampered ciphertext | AES-GCM authentication tag validation |
| Plaintext mail protocol downgrade | TLS/STARTTLS only |
| SQL injection in mailbox queries | Parameterized SQL |
| Cross-user notification access | Recipient scoping on read and update |
| Receiving another user's live events | Events are filtered by the token subject |
| Token leaking through a WebSocket URL | The desktop uses the `Authorization` header, not the query fallback |
| Sensitive data in crash reports | Client and server redaction, opt-in upload, size and rate limits |
| Password database leak | Argon2id hashes, not plaintext |
| Missing server secrets | Startup and Compose fail closed |
| UI faking a healthy security state | Security status comes from Rust; errors are shown |
| Unbounded local audit growth | 500-row cap |
| Installer tampering in transit | SHA-256 verification by the launcher |

### Not protected against

| Threat | Status |
| --- | --- |
| Compromised OS user or malware with access to the app data directory | Not protected. Use OS account hygiene, disk encryption, and endpoint protection |
| Malware that can read the unlocked Windows Credential Manager | Not protected by Elyra |
| Account takeover at the mail provider | Depends on provider controls; use strong unique app passwords and 2FA |
| OAuth token theft | Access and refresh tokens stay in the OS keychain and never reach the webview; malware that can read an unlocked keychain is still out of scope |
| Server database exposure | Hosted plaintext mail and metadata remain readable. E2EE payloads remain encrypted |
| Relay abuse | Per-process limits do not enforce a global quota |
| Phishing or malicious message content | Shield adds local heuristics and optional reputation checks, but no filter is complete; social engineering remains possible |
| Denial of service | Login and registration share a process-local limit of 10 requests per IP per 60 seconds |
| Supply-chain compromise | Reduced, not eliminated: the workspace `Cargo.lock` is current, Rust CI uses `--locked`, and weekly Dependabot PRs are enabled; release workflows may still resolve fresh versions |
| Full forensic tamper resistance | Local audit log is not tamper-evident |
| Metadata leakage to mail providers | IMAP/SMTP inherently reveals connection metadata to the provider |

## Known gaps and follow-ups

These are documented so operators can make informed decisions:

1. **Open registration.** Anyone who can reach the server can create an account.
   Add an invite code or admin approval before public exposure.
2. **Relay limits.** Monitor aggregate sending across instances.
3. **SMTP XOAUTH2 for Google/Microsoft.** OAuth covers IMAP and SMTP XOAUTH2;
   providers/tenants that block it still need the relay or an app password.
4. **No server refresh tokens.** Server sessions expire; OAuth provider sessions refresh in the desktop app.
5. **No password reset or email verification.**
6. **CORS.** Configure trusted origins in `ELYRA_CORS_ORIGINS`. The API ignores `*`.
7. **CSP scope.** Review inline style use and broad HTTP/HTTPS connections.
8. **No mailbox encryption at rest.**
9. **No scheduled sync.** Sync is user-triggered.
10. **Redis unused.** It is deployed for future sessions/queues/realtime work.
11. **Shield is heuristic.** Detection is not a guarantee. External reputation
    checks depend on the user's provider keys and quotas.
12. **E2EE scope.** Only new encrypted messages between personal addresses on the same Elyra server. Shared mail, historical plaintext and external SMTP are outside this scope.
13. **External scanning reveals URLs.** VirusTotal and Google Safe Browsing
    receive the links extracted from opened messages unless external scanning is
    disabled.
14. **Attachment scanning is heuristic.** Local classification catches known
    dangerous types but is not a full antivirus. ClamAV must be installed and
    enabled separately, and VirusTotal uploads reveal the file to a third party
    even with consent.

## Security checklist for operators

Before exposing an Elyra server publicly:

- [ ] Use HTTPS with a valid certificate (Caddy profile or a reverse proxy).
- [ ] Set a unique `ELYRA_JWT_SECRET` of at least 32 random characters.
- [ ] Set a strong, unique `POSTGRES_PASSWORD`.
- [ ] Keep PostgreSQL, Redis, and the API off the public network.
- [ ] Restrict the firewall to SSH, HTTP, and HTTPS.
- [ ] Publish SPF, DKIM, and DMARC for the relay sending domain.
- [ ] Use a dedicated relay mailbox or transactional provider.
- [ ] Verify registration and mail limits behind your reverse proxy.
- [ ] Back up PostgreSQL and test restores.
- [ ] Monitor API logs and relay failures.
- [ ] Decide whether open registration is acceptable for your audience.
- [ ] Tell users that relayed mail transits the server's SMTP provider.

## Security checklist for users

- [ ] Download only from the official releases page and verify the checksum.
- [ ] Use app-specific passwords, not your main provider password.
- [ ] Enable 2FA at the mail provider.
- [ ] Keep Windows and Elyra updated.
- [ ] Use full-disk encryption if the device may be lost.
- [ ] Treat JSON exports and database backups as sensitive.
- [ ] Sign out of Elyra Cloud on shared machines.
- [ ] Remove unused mail accounts so their keychain entries are deleted.

## Incident response

If you suspect a compromise:

1. **Mail account:** revoke the app password at the provider, remove the account
   in Elyra, and create a new app password.
2. **Elyra Cloud account:** change the password on the server, sign out on all
   devices, and rotate `ELYRA_JWT_SECRET` to invalidate all tokens.
3. **Server:** rotate `ELYRA_JWT_SECRET`, database and Redis passwords, and relay
   SMTP credentials; review API logs; restore from a known-good backup if data
   integrity is in doubt.
4. **Device:** disconnect from the network, run endpoint protection, rotate every
   credential stored in the keychain, and rebuild if malware is confirmed.
5. **Relay abuse:** disable `ELYRA_SMTP_HOST`, rotate relay credentials, and
   review provider logs.

Because there is no token revocation list, rotating the JWT secret is the
fastest way to invalidate all sessions.

## Independent audit preparation

Before commissioning a review, record the exact commit, dependencies, supported
platforms and test configuration. Use disposable accounts and synthetic mail.
Include Vault import, locking and recovery, E2EE contact verification and
delivery, server authorization across organizations, and the Windows signing
and update process. Agree on a private reporting channel with the reviewer.

Record the reviewer, coverage, exclusions, dates and retest results before
describing any release as independently audited.

## Reporting a vulnerability

Use [GitHub private reporting](https://github.com/imtiredwhenitalk/Elyra/security/advisories/new).
Do not post details in a public issue. Read the [security policy](../../SECURITY.md) and include:

- Affected version and component.
- Reproduction steps or proof of concept.
- Impact assessment.
- Whether the issue is already public.

Please allow time for a fix before disclosure.

## Related pages

- [Architecture](architecture/ARCHITECTURE.md) — components and trust boundaries.
- [Server and API](server.md) — authentication and endpoint behavior.
- [Deployment](deployment.md) — production hardening steps.
- [`docs/security/ARCHITECTURE.md`](security/ARCHITECTURE.md) — short directory
  scope note.
- [`docs/security/e2ee.md`](security/e2ee.md) — planned end-to-end encryption
  protocol, threat model, key lifecycle, and limitations.
- [`docs/crypto/README.md`](crypto/README.md) — crypto layer notes.
