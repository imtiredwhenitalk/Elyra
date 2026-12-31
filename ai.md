# Elyra

**Elyra** is a privacy-focused email client that brings your inbox, security and communication into one place.

It connects multiple email providers (Gmail, Proton Mail, Outlook and others) and filters and prioritizes important messages. The goal is to make email simpler, more private and more secure.

**Contents:** [Features](#features) · [Rules](#rules) · [Tech stack](#tech-stack) · [Project layout](#project-layout) · [Architecture](#architecture) · [Changes](#changes)

---

## Features

| Feature | Description |
|---|---|
| **Unified inbox** | Manage emails from different providers in one application. |
| **Smart filtering** | Separate important emails, services, notifications and other messages. |
| **Desktop-first experience** | Important emails and notifications are always within reach. |
| **Privacy-focused architecture** | Minimize unnecessary access to your personal data. |
| **Strong security** | Protection against unauthorized access and common attack vectors. |
| **Encrypted communication** | Secure email communication where supported. |
| **Cross-provider messaging** | Communicate with users across different email services. |
| **Fast and lightweight** | Stays responsive even with large inboxes. |

---

## Rules

1. **Architecture permission.** Do not change the architecture without my permission. You may change code and documentation.
2. **Completion marks.** When you finish something, mark it with `[200 OK]` or `[OK]`.
3. **Additions.** If something is missing, you may add or create it, but record what was added or modified in a "Changes" section.

---

## Tech stack

| Layer | Technology | Purpose / notes |
|---|---|---|
| Desktop app | Rust + Tauri | Fast, low RAM usage, good security baseline |
| UI | Static HTML, CSS, JavaScript | The shipped 0.8.12 interface. React + TypeScript is the intended future direction (not implemented) |
| Backend | Rust | Security, concurrency, productivity |
| Crypto | Rust | Memory safety, crypto ecosystem |
| Local database | SQLite | Local cache, index, settings |
| API | REST + WebSocket | Synchronization and authenticated real-time events |
| Server database | PostgreSQL | Accounts, metadata, settings |
| Deployment | Docker | Simple backend deployment |
| Secrets | OS keychain / secure storage | Tokens are never just stored in a file |

---

## Project layout

This is the actual 0.8.12 layout. See [`docs/en/ARCHITECTURE.md`](docs/en/ARCHITECTURE.md) for the full explanation. Documentation is available in English (`docs/en/`) and Ukrainian (`docs/ua/`); choose a language at [`docs/README.md`](docs/README.md).

```text
Elyra/
├── ai.md                     # Project rules, intended stack, context
├── README.md                 # Project overview and downloads
├── task.md                   # Feature checklist and roadmap status
├── changes.md                # Chronological implementation log
├── Cargo.toml                # Rust workspace (crypto, server, launcher, desktop)
├── apps/                     # Client applications
│   ├── desktop/              # Tauri 2 desktop app (Rust core + static UI)
│   │   ├── src/              # Static HTML/CSS/JS UI
│   │   │   ├── index.html    # Shell and inline SVG sprite
│   │   │   ├── styles.css    # Themes, accents, density, responsive rules
│   │   │   ├── main.js       # State, rendering, modals, command palette
│   │   │   ├── components/   # CryptoCard.js
│   │   │   ├── pages/        # SecurityPage.js
│   │   │   └── services/     # tauri.js invoke wrapper + browser fallback
│   │   ├── src-tauri/        # Rust core and Tauri config
│   │   ├── services/         # sendemail.rs, compiled into the desktop crate
│   │   └── package.json      # Tauri CLI only; no bundler
│   └── launcher/             # Portable Windows installer/updater CLI (Rust)
├── packages/                 # Shared workspace packages
│   ├── crypto/               # AES-256-GCM primitives (Rust)
│   ├── types/                # Shared TypeScript interfaces and types
│   └── ui/                   # Framework-neutral UI primitives (not yet wired in)
├── server/                   # Backend API server (Rust, Axum)
│   └── src/
│       ├── api.rs            # REST routes
│       ├── auth.rs           # Argon2id + JWT authentication
│       ├── database.rs       # PostgreSQL schema
│       ├── sync.rs           # Sync cursors
│       ├── users.rs          # User accounts
│       ├── events.rs         # Per-user live event hub for WebSocket subscribers
│       ├── reports.rs        # Consent-gated, server-redacted crash reports
│       └── mailer.rs         # Optional SMTP relay
├── web/                      # Static marketing/download website
├── docs/                     # Documentation (two languages)
│   ├── README.md             # Language selector
│   ├── en/                   # English documentation (canonical)
│   │   ├── README.md         # Documentation index
│   │   ├── getting-started.md
│   │   ├── user-guide.md
│   │   ├── ARCHITECTURE.md
│   │   ├── server.md         # Server and API reference
│   │   ├── security.md       # Security model and threat model
│   │   ├── development.md    # Build, test, release
│   │   ├── deployment.md     # Production deployment overview
│   │   ├── troubleshooting.md
│   │   ├── reference/        # configuration.md, tauri-commands.md
│   │   ├── deploy/           # SERVER.md, VERIFY.md
│   │   ├── architecture/     # Short directory scope note
│   │   ├── crypto/           # Crypto layer notes
│   │   └── security/         # Security architecture note
│   └── ua/                   # Ukrainian documentation (same structure)
├── infrastructure/           # DevOps and deployment
│   ├── build/                # Development helper scripts
│   ├── docker/               # Development Compose stack
│   ├── deployment/           # Production Compose, deploy.sh, Caddyfile
│   └── web/                  # Nginx config for the production site
└── .github/workflows/        # CI, release, Pages, server deploy
```

---

## Architecture

```text
                  ┌───────────────────────┐
                  │   Elyra Desktop App   │
                  └───────────┬───────────┘
                              │
                  ┌───────────▼───────────┐
                  │     Tauri / Rust      │
                  │   Application Core    │
                  └─────┬───────────┬─────┘
                        │           │
          ┌─────────────┘           └─────────────┐
          ▼                                       ▼
┌───────────────────┐                   ┌───────────────────┐
│   Email Engine    │                   │   Crypto Engine   │
│                   │                   │                   │
│ Gmail (IMAP)      │                   │ AES-256-GCM       │
│ Proton Bridge*    │                   │ SHA-256           │
│ Outlook (IMAP)    │                   │ Key in memory     │
│ IMAP/SMTP         │                   │ (keychain)        │
└─────────┬─────────┘                   └───────────────────┘
          │
          ▼
┌───────────────────┐
│   Local Storage   │
│                   │
│ SQLite            │
│ Email cache       │
│ Search index      │
│ Settings          │
└─────────┬─────────┘
          │ HTTPS
          ▼
┌───────────────────┐
│   Elyra Backend   │
│       (Rust)      │
└─────────┬─────────┘
          │
          ├──► PostgreSQL     accounts, metadata
          ├──► REST API       sync, mail, crash reports
          ├──► WebSocket      live events (/v1/events/ws)
          └──► Argon2id/JWT   auth for REST and WebSocket
```
