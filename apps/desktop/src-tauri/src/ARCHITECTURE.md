# Rust application architecture

Rust modules are grouped into four domains: `mail/` (mailbox, providers, OAuth,
sync, senders, priority, search and send), `shield/` (local analysis,
attachments, policy, reputation and threat intelligence), `vault/` (OS keychain
secrets, optional encrypted storage in `store.rs`, keys and encryption) and `platform/` (storage, cloud, integrations,
updates, reporting and diagnostics). `lib.rs` owns the Tauri entry point and
command handlers. Keep filesystem, database, and network operations on the Rust
side.
