//! Opt-in local vault. Only ciphertext is committed to SQLite.
//! A distinct authenticated domain separates portable copies from live records.
use super::secrets;
use crate::platform::storage;
use aes_gcm::{
    aead::{Aead, Payload},
    Aes256Gcm, KeyInit, Nonce,
};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD, Engine};
use rand::{rngs::OsRng, RngCore};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use std::{
    collections::BTreeMap,
    io::Write,
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};
use tauri::Manager;
use zeroize::Zeroizing;

type Items = BTreeMap<String, Zeroizing<String>>;
type Key = Zeroizing<[u8; 32]>;
type Result<T> = std::result::Result<T, String>;
const LIVE: &[u8] = b"ELYRA-V1";
const COPY: &[u8] = b"ELYRA-B1";
const MAX: usize = 8 * 1024 * 1024;
const TTL: Duration = Duration::from_secs(300);
const LOCKED: &str = "Unlock Elyra Security Vault in Settings.";
const INVALID: &str = "Incorrect master password or damaged vault.";
const DB: &str = "Vault storage unavailable.";
static STORE: Mutex<Option<Store>> = Mutex::new(None);

struct Session {
    key: Key,
    started: Instant,
    wall: SystemTime,
}
struct Store {
    db: Connection,
    session: Option<Session>,
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| "Random source unavailable.")?;
    Ok(bytes)
}
fn derive(password: &str, salt: &[u8]) -> Result<Key> {
    let mut key = Zeroizing::new([0u8; 32]);
    let params = Params::new(65536, 3, 1, Some(32)).map_err(|_| INVALID)?;
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut *key)
        .map_err(|_| INVALID)?;
    Ok(key)
}
fn seal<T: serde::Serialize>(kind: &[u8], salt: &[u8], key: &Key, data: &T) -> Result<Vec<u8>> {
    let plain = Zeroizing::new(serde_json::to_vec(data).map_err(|_| INVALID)?);
    if plain.len() + 52 > MAX {
        return Err("Vault too large.".into());
    }
    let nonce = random::<12>()?;
    let mut header = [kind, salt, &nonce].concat();
    let cipher = Aes256Gcm::new_from_slice(&**key).map_err(|_| INVALID)?;
    let body = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: &plain,
                aad: &header,
            },
        )
        .map_err(|_| INVALID)?;
    header.extend(body);
    Ok(header)
}
fn salt<'a>(blob: &'a [u8], kind: &[u8]) -> Result<&'a [u8]> {
    if !(52..=MAX).contains(&blob.len()) || !blob.starts_with(kind) {
        return Err(INVALID.into());
    }
    Ok(&blob[8..24])
}
fn open<T: serde::de::DeserializeOwned>(kind: &[u8], key: &Key, blob: &[u8]) -> Result<T> {
    salt(blob, kind)?;
    let cipher = Aes256Gcm::new_from_slice(&**key).map_err(|_| INVALID)?;
    let plain = Zeroizing::new(
        cipher
            .decrypt(
                Nonce::from_slice(&blob[24..36]),
                Payload {
                    msg: &blob[36..],
                    aad: &blob[..36],
                },
            )
            .map_err(|_| INVALID)?,
    );
    serde_json::from_slice(&plain).map_err(|_| INVALID.into())
}
fn load(db: &Connection) -> Result<Option<Vec<u8>>> {
    db.query_row("SELECT body FROM security_vault WHERE id=1", [], |r| {
        r.get(0)
    })
    .optional()
    .map_err(|_| DB.into())
}
fn save(db: &Connection, body: Vec<u8>) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO security_vault(id,body) VALUES(1,?1)",
        [body],
    )
    .map_err(|_| DB)?;
    Ok(())
}
impl Store {
    fn new(db: Connection) -> Result<Self> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS security_vault(id INTEGER PRIMARY KEY CHECK(id=1), body BLOB NOT NULL)").map_err(|_|DB)?;
        Ok(Self { db, session: None })
    }
    fn expire(&mut self) {
        if self.session.as_ref().is_some_and(|s| {
            s.started.elapsed() >= TTL || s.wall.elapsed().map_or(true, |age| age >= TTL)
        }) {
            self.session = None
        }
    }
    fn access<T>(
        &mut self,
        system: impl FnOnce() -> Result<T>,
        local: impl FnOnce(&mut Items) -> Result<T>,
        write: bool,
    ) -> Result<T> {
        self.expire();
        let tx = self
            .db
            .transaction_with_behavior(if write {
                TransactionBehavior::Immediate
            } else {
                TransactionBehavior::Deferred
            })
            .map_err(|_| DB)?;
        let Some(blob) = load(&tx)? else {
            return system();
        };
        let session = self.session.as_ref().ok_or(LOCKED)?;
        let mut items: Items = open(LIVE, &session.key, &blob)?;
        let value = local(&mut items)?;
        if write {
            save(&tx, seal(LIVE, salt(&blob, LIVE)?, &session.key, &items)?)?;
        }
        tx.commit().map_err(|_| DB)?;
        Ok(value)
    }
}
pub(crate) fn initialize(app: &tauri::AppHandle) -> Result<()> {
    let store = Store::new(storage::connection(app)?)?;
    *STORE.lock().map_err(|_| DB)? = Some(store);
    std::thread::Builder::new()
        .name("vault-lock".into())
        .spawn(|| loop {
            std::thread::sleep(Duration::from_secs(1));
            if let Ok(mut guard) = STORE.lock() {
                if let Some(store) = guard.as_mut() {
                    store.expire()
                }
            }
        })
        .map_err(|_| DB)?;
    Ok(())
}
fn with_store<T>(f: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
    let mut guard = STORE.lock().map_err(|_| DB)?;
    let store = guard.as_mut().ok_or(DB)?;
    store.expire();
    f(store)
}
pub(crate) fn access<T>(
    system: impl FnOnce() -> Result<T>,
    local: impl FnOnce(&mut Items) -> Result<T>,
    write: bool,
) -> Result<T> {
    with_store(|s| s.access(system, local, write))
}

// Bind numeric IDs to their local identities before restoring any credentials.
type Identities = BTreeMap<String, String>;
fn identities(db: &Connection) -> Result<Identities> {
    let mut ids = Identities::new();
    ids.insert(secrets::cloud_session_user().into(), "cloud".into());
    let mut stmt=db.prepare("SELECT 'imap-account-'||id, json_array(provider,email,username,imap_host,smtp_host) FROM accounts
 UNION ALL SELECT 'oauth-account-'||id, json_array(provider,email,username,imap_host,smtp_host) FROM accounts
 UNION ALL SELECT 'integration-'||provider,provider FROM api_integrations
 UNION ALL SELECT 'crypto-key-'||id,fingerprint FROM crypto_keys WHERE status!='revoked'
 UNION ALL SELECT 'crypto-encryption-key-'||id,fingerprint FROM crypto_encryption_keys WHERE status!='revoked'").map_err(|_|DB)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|_| DB)?;
    for row in rows {
        let (k, v) = row.map_err(|_| DB)?;
        ids.insert(k, v);
    }
    Ok(ids)
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Backup {
    ids: Identities,
    items: Items,
}

fn migrate(ids: &Identities, read: impl Fn(&str) -> Result<Option<String>>) -> Result<Items> {
    let mut items = Items::new();
    for name in ids.keys() {
        if let Some(value) =
            read(name).map_err(|_| "System keyring unavailable. Unlock it and retry.")?
        {
            items.insert(name.clone(), Zeroizing::new(value));
        }
    }
    Ok(items)
}
fn merge(items: &mut Items, ids: &Identities, backup: Backup) -> Result<usize> {
    if backup
        .items
        .keys()
        .any(|k| !ids.contains_key(k) || ids.get(k) != backup.ids.get(k))
    {
        return Err(
            "Backup belongs to different accounts or keys. Restore the matching workspace first."
                .into(),
        );
    }
    let before = items.len();
    for (name, value) in backup.items {
        items.entry(name).or_insert(value);
    }
    Ok(items.len() - before)
}

impl Store {
    fn action(
        &mut self,
        action: &str,
        password: &str,
        encoded: &str,
        downloads: Option<std::path::PathBuf>,
    ) -> Result<String> {
        self.expire();
        if action == "lock" {
            self.session = None;
            return Ok("Vault locked.".into());
        }
        if password.len() > 1024 {
            return Err(INVALID.into());
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| DB)?;
        let current = load(&tx)?;
        let mut next = None;
        let message = match action {
            "create" | "import" if current.is_none() => {
                if password.chars().count() < 12 {
                    return Err("Use at least 12 characters.".into());
                }
                let mut items = if action == "import" {
                    migrate(&identities(&tx)?, secrets::read_system)?
                } else {
                    Items::new()
                };
                let legacy: Option<String> = tx
                    .query_row(
                        "SELECT value FROM settings WHERE key='cloud_session'",
                        [],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(|_| DB)?;
                if let Some(raw) = legacy {
                    if action != "import" {
                        return Err(
                            "Use Create and import to migrate the legacy cloud session.".into()
                        );
                    }
                    items
                        .entry(secrets::cloud_session_user().into())
                        .or_insert(Zeroizing::new(raw));
                    tx.execute("DELETE FROM settings WHERE key='cloud_session'", [])
                        .map_err(|_| DB)?;
                }
                let salt = random::<16>()?;
                let key = derive(password, &salt)?;
                save(&tx, seal(LIVE, &salt, &key, &items)?)?;
                next = Some(key);
                format!("Vault created. Imported {} entries.", items.len())
            }
            "unlock" => {
                let blob = current.as_deref().ok_or(LOCKED)?;
                let key = derive(password, salt(blob, LIVE)?)?;
                let _: Items = open(LIVE, &key, blob)?;
                next = Some(key);
                "Vault unlocked for 5 minutes.".into()
            }
            "backup" => {
                let session = self.session.as_ref().ok_or(LOCKED)?;
                let blob = current.as_deref().ok_or(LOCKED)?;
                let data = Backup {
                    ids: identities(&tx)?,
                    items: open(LIVE, &session.key, blob)?,
                };
                let bytes = seal(COPY, salt(blob, LIVE)?, &session.key, &data)?;
                let name = format!("Elyra-{}.elyravault", u64::from_le_bytes(random()?));
                let path = downloads
                    .ok_or("Downloads folder unavailable.")?
                    .join(&name);
                let mut options = std::fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                let mut file = options
                    .open(path)
                    .map_err(|_| "Cannot create backup in Downloads.")?;
                file.write_all(&bytes)
                    .and_then(|_| file.sync_all())
                    .map_err(|_| "Incomplete backup. Retry.")?;
                format!("Saved {name} in Downloads.")
            }
            "restore" => {
                if current.is_some() && self.session.is_none() {
                    return Err(LOCKED.into());
                }
                if encoded.len() > MAX.div_ceil(3) * 4 {
                    return Err(INVALID.into());
                }
                let bytes = STANDARD.decode(encoded).map_err(|_| INVALID)?;
                let source = derive(password, salt(&bytes, COPY)?)?;
                let backup: Backup = open(COPY, &source, &bytes)?;
                let (mut items, salt_bytes, key) = if let Some(blob) = current {
                    let key = &self.session.as_ref().ok_or(LOCKED)?.key;
                    (
                        open::<Items>(LIVE, key, &blob)?,
                        salt(&blob, LIVE)?.to_vec(),
                        key.clone(),
                    )
                } else {
                    let fresh = random::<16>()?;
                    (Items::new(), fresh.to_vec(), derive(password, &fresh)?)
                };
                let count = merge(&mut items, &identities(&tx)?, backup)?;
                save(&tx, seal(LIVE, &salt_bytes, &key, &items)?)?;
                if self.session.is_none() {
                    next = Some(key)
                }
                format!("Restored {count} missing entries. Existing entries kept.")
            }
            _ => return Err("Action unavailable. Refresh vault status.".into()),
        };
        tx.commit().map_err(|_| DB)?;
        if let Some(key) = next {
            self.session = Some(Session {
                key,
                started: Instant::now(),
                wall: SystemTime::now(),
            })
        }
        Ok(message)
    }
}
#[tauri::command]
pub(crate) async fn vault_action(
    app: tauri::AppHandle,
    action: String,
    password: String,
    backup: String,
) -> Result<String> {
    let password = Zeroizing::new(password);
    tauri::async_runtime::spawn_blocking(move || {
        let downloads = app.path().download_dir().ok();
        with_store(|s| s.action(&action, &password, &backup, downloads))
    })
    .await
    .map_err(|_| DB.to_string())?
}
#[tauri::command]
pub(crate) async fn vault_status() -> Result<String> {
    tauri::async_runtime::spawn_blocking(|| {
        with_store(|s| {
            Ok(if load(&s.db)?.is_none() {
                "system"
            } else if s.session.is_some() {
                "unlocked"
            } else {
                "locked"
            }
            .to_owned())
        })
    })
    .await
    .map_err(|_| DB.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Store {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE accounts(id,provider,email,username,imap_host,smtp_host);
 INSERT INTO accounts VALUES(1,'local','demo@example.org','demo','imap.example.org','smtp.example.org');
 CREATE TABLE api_integrations(provider);
 CREATE TABLE crypto_keys(id,fingerprint,status);
 CREATE TABLE crypto_encryption_keys(id,fingerprint,status);
 CREATE TABLE settings(key,value);").unwrap();
        Store::new(db).unwrap()
    }

    #[test]
    fn wrong_password_tampering_and_timeout_deny_access() {
        let mut store = fixture();
        let password = Zeroizing::new(format!("{:?}", random::<16>().unwrap()));
        assert!(store.action("create", "", "", None).is_err());
        store.action("create", &password, "", None).unwrap();
        store
            .access(
                || panic!(),
                |items| {
                    items.insert("demo".into(), Zeroizing::new("temporary marker".into()));
                    Ok(())
                },
                true,
            )
            .unwrap();
        let mut blob = load(&store.db).unwrap().unwrap();
        assert!(!String::from_utf8_lossy(&blob).contains("temporary marker"));
        store.session.as_mut().unwrap().started -= TTL;
        assert!(store.access(|| panic!(), |_| Ok(()), false).is_err());
        assert!(store.session.is_none());
        assert!(store.action("unlock", "invalid", "", None).is_err());
        assert!(store.session.is_none());
        store.action("unlock", &password, "", None).unwrap();
        store
            .access(
                || panic!(),
                |items| {
                    assert!(items.contains_key("demo"));
                    Ok(())
                },
                false,
            )
            .unwrap();
        *blob.last_mut().unwrap() ^= 1;
        save(&store.db, blob).unwrap();
        assert!(store.access(|| panic!(), |_| Ok(()), true).is_err());
        store.action("lock", "", "", None).unwrap();
        assert!(store.action("unlock", &password, "", None).is_err());
    }

    #[test]
    fn migration_fails_closed_and_restore_never_overwrites() {
        let mut store = fixture();
        let ids = identities(&store.db).unwrap();
        assert!(migrate(&ids, |_| Err("unavailable".into())).is_err());
        let items = migrate(&ids, |name| {
            Ok((name == secrets::account_user(1)).then(|| "original".into()))
        })
        .unwrap();
        assert_eq!(items.len(), 1);
        let password = Zeroizing::new(format!("{:?}", random::<16>().unwrap()));
        let salt = random::<16>().unwrap();
        let key = derive(&password, &salt).unwrap();
        let backup = Backup { ids, items };
        let bytes = seal(COPY, &salt, &key, &backup).unwrap();
        assert!(open::<Items>(LIVE, &key, &bytes).is_err());
        let encoded = STANDARD.encode(bytes);
        store.action("restore", &password, &encoded, None).unwrap();
        store
            .access(
                || panic!(),
                |items| {
                    let value = items.get_mut(&secrets::account_user(1)).unwrap();
                    assert!(value.as_str() == "original");
                    **value = "new".into();
                    Ok(())
                },
                true,
            )
            .unwrap();
        store.action("restore", &password, &encoded, None).unwrap();
        store
            .access(
                || panic!(),
                |items| {
                    assert!(items[&secrets::account_user(1)].as_str() == "new");
                    Ok(())
                },
                false,
            )
            .unwrap();
        store
            .db
            .execute("UPDATE accounts SET email='other@example.org'", [])
            .unwrap();
        assert!(store.action("restore", &password, &encoded, None).is_err());
    }
}
