//! Route secrets to the opt-in encrypted Vault or to the system keychain.
//!
//! The system backend uses Windows Credential Manager or Linux Secret Service.
//! The SQLite `settings.cloud_session` row is only read once to migrate sessions
//! created by older releases.

const SERVICE: &str = "com.elyra.desktop";
const CLOUD_SESSION_USER: &str = "cloud_session";

#[cfg(any(windows, unix))]
mod platform {
    use super::SERVICE;

    fn entry(user: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, user)
            .map_err(|error| format!("Could not open the OS keychain: {error}"))
    }

    pub(crate) fn set_secret(user: &str, value: &str) -> Result<(), String> {
        entry(user)?
            .set_password(value)
            .map_err(|error| format!("Could not save the secret in the OS keychain: {error}"))
    }

    pub(crate) fn get_secret(user: &str) -> Result<Option<String>, String> {
        match entry(user)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(format!(
                "Could not read the secret from the OS keychain: {error}"
            )),
        }
    }

    pub(crate) fn delete_secret(user: &str) -> Result<(), String> {
        match entry(user)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(format!(
                "Could not delete the secret from the OS keychain: {error}"
            )),
        }
    }

    pub(crate) fn available() -> bool {
        match entry("availability-probe") {
            Ok(probe) => match probe.get_password() {
                Ok(_) | Err(keyring::Error::NoEntry) => true,
                Err(_) => false,
            },
            Err(_) => false,
        }
    }
}

#[cfg(not(any(windows, unix)))]
mod platform {
    pub(crate) fn set_secret(_user: &str, _value: &str) -> Result<(), String> {
        Err("The OS keychain is not available on this platform".to_string())
    }

    pub(crate) fn get_secret(_user: &str) -> Result<Option<String>, String> {
        Err("The OS keychain is not available on this platform".to_string())
    }

    pub(crate) fn delete_secret(_user: &str) -> Result<(), String> {
        Err("The OS keychain is not available on this platform".to_string())
    }

    pub(crate) fn available() -> bool {
        false
    }
}

pub(crate) use platform::get_secret as read_system;

pub(crate) fn get_secret(user: &str) -> Result<Option<String>, String> {
    super::store::access(
        || platform::get_secret(user),
        |items| Ok(items.get(user).map(|v| v.to_string())),
        false,
    )
}

pub(crate) fn set_secret(user: &str, value: &str) -> Result<(), String> {
    super::store::access(
        || platform::set_secret(user, value),
        |items| {
            items.insert(user.into(), zeroize::Zeroizing::new(value.to_owned()));
            Ok(())
        },
        true,
    )
}

pub(crate) fn delete_secret(user: &str) -> Result<(), String> {
    super::store::access(
        || platform::delete_secret(user),
        |items| {
            items.remove(user);
            Ok(())
        },
        true,
    )
}

pub(crate) fn available() -> bool {
    super::store::access(|| Ok(platform::available()), |_| Ok(true), false).unwrap_or(false)
}

#[derive(Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum VaultCheck {
    Ready,
    WriteFailed,
    ReadFailed,
    CleanupFailed,
}

// Return only fixed outcomes to the webview, never keyring errors or values.
fn probe(
    write: impl FnOnce(&str, &str) -> Result<(), String>,
    read: impl FnOnce(&str) -> Result<Option<String>, String>,
    delete: impl FnOnce(&str) -> Result<(), String>,
) -> VaultCheck {
    use rand::{rngs::OsRng, RngCore};
    let mut id = [0u8; 16];
    if OsRng.try_fill_bytes(&mut id).is_err() {
        return VaultCheck::WriteFailed;
    }
    let user = format!("vault-probe-{:032x}", u128::from_le_bytes(id));
    let marker = "Elyra storage check";
    if write(&user, marker).is_err() {
        return VaultCheck::WriteFailed;
    }
    let matches = matches!(read(&user), Ok(Some(value)) if value == marker);
    if delete(&user).is_err() {
        VaultCheck::CleanupFailed
    } else if matches {
        VaultCheck::Ready
    } else {
        VaultCheck::ReadFailed
    }
}

#[cfg(any(test, target_os = "linux"))]
fn provider_label(executable: &str) -> &'static str {
    match executable {
        "gnome-keyring-daemon" => "GNOME Keyring",
        "kwalletd" | "kwalletd5" | "kwalletd6" => "KDE Wallet",
        _ => "Linux Secret Service",
    }
}

// Diagnostic hint only. The desktop environment need not own the D-Bus service.
#[cfg(target_os = "linux")]
fn linux_provider() -> Option<&'static str> {
    let bus = dbus::blocking::Connection::new_session().ok()?;
    let proxy = bus.with_proxy(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        std::time::Duration::from_secs(2),
    );
    let (pid,): (u32,) = proxy
        .method_call(
            "org.freedesktop.DBus",
            "GetConnectionUnixProcessID",
            ("org.freedesktop.secrets",),
        )
        .ok()?;
    let path = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    Some(provider_label(path.file_name()?.to_str()?))
}

#[tauri::command]
pub(crate) async fn check_security_vault() -> Result<(&'static str, VaultCheck), String> {
    let backend = if cfg!(target_os = "linux") {
        "Linux Secret Service"
    } else if cfg!(windows) {
        "Windows Credential Manager"
    } else {
        return Err("Unsupported vault backend".into());
    };
    tauri::async_runtime::spawn_blocking(move || {
        let outcome = probe(
            platform::set_secret,
            platform::get_secret,
            platform::delete_secret,
        );
        #[cfg(target_os = "linux")]
        let backend = linux_provider().unwrap_or(backend);
        (backend, outcome)
    })
    .await
    .map_err(|_| "Vault check interrupted".to_string())
}

pub(crate) fn cloud_session_user() -> &'static str {
    CLOUD_SESSION_USER
}

pub(crate) fn account_user(account_id: i64) -> String {
    format!("imap-account-{account_id}")
}

pub(crate) fn integration_user(provider: &str) -> String {
    format!("integration-{provider}")
}

pub(crate) fn oauth_user(account_id: i64) -> String {
    format!("oauth-account-{account_id}")
}

pub(crate) fn crypto_key_user(key_id: i64) -> String {
    format!("crypto-key-{key_id}")
}

pub(crate) fn crypto_encryption_key_user(key_id: i64) -> String {
    format!("crypto-encryption-key-{key_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_known_keyring_providers() {
        assert_eq!(provider_label("kwalletd6"), "KDE Wallet");
        assert_eq!(provider_label("kwalletd5"), "KDE Wallet");
        assert_eq!(provider_label("gnome-keyring-daemon"), "GNOME Keyring");
        assert_eq!(provider_label("unknown"), "Linux Secret Service");
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "Requires a running Secret Service and an unlocked test keyring"]
    fn linux_vault_round_trip() {
        assert_eq!(
            probe(
                platform::set_secret,
                platform::get_secret,
                platform::delete_secret
            ),
            VaultCheck::Ready
        );
        if let Ok(expected) = std::env::var("ELYRA_TEST_KEYRING") {
            assert_eq!(linux_provider(), Some(expected.as_str()));
        }
    }

    #[test]
    fn probe_round_trip_uses_an_isolated_entry() {
        let entry = std::cell::RefCell::new(None);
        let result = probe(
            |user, value| {
                assert!(user.starts_with("vault-probe-"));
                entry.replace(Some((user.to_owned(), value.to_owned())));
                Ok(())
            },
            |user| {
                let saved = entry.borrow();
                let (name, value) = saved.as_ref().unwrap();
                assert_eq!(name, user);
                Ok(Some(value.clone()))
            },
            |user| {
                assert_eq!(entry.take().unwrap().0, user);
                Ok(())
            },
        );
        assert_eq!(result, VaultCheck::Ready);
        assert!(entry.borrow().is_none());
    }

    #[test]
    fn failed_reads_still_clean_up() {
        for result in [Ok(None), Ok(Some("wrong".into())), Err("locked".into())] {
            let mut cleaned = false;
            let status = probe(
                |_, _| Ok(()),
                |_| result,
                |_| {
                    cleaned = true;
                    Ok(())
                },
            );
            assert!(cleaned);
            assert_eq!(status, VaultCheck::ReadFailed);
        }
    }

    #[test]
    fn vault_reports_write_and_cleanup_failures() {
        assert_eq!(
            probe(|_, _| Err("locked".into()), |_| panic!(), |_| panic!()),
            VaultCheck::WriteFailed
        );
        assert_eq!(
            probe(|_, _| Ok(()), |_| Ok(None), |_| Err("locked".into())),
            VaultCheck::CleanupFailed
        );
    }
}
