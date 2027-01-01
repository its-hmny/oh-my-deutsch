//! The learner's API keys, in the system keychain: the Keychain on macOS, the
//! Credential Manager on Windows, and the Secret Service (GNOME Keyring, KWallet)
//! on Linux. Never in the progress database or a file of the app's, so a backup
//! never carries them. Every call can block, e.g. while the keychain asks to be
//! unlocked, so the UI calls them off its thread.

use super::Provider;

/// The keychain entries' service name; the account is the provider.
const SERVICE: &str = "oh-my-deutsch";

fn entry(provider: Provider) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, provider.id()).map_err(describe)
}

/// The saved key for `provider`, if there is one.
pub fn read(provider: Provider) -> Result<Option<String>, String> {
    match entry(provider)?.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(describe(err)),
    }
}

/// Saves `key` for `provider`, replacing the one there was.
pub fn save(provider: Provider, key: &str) -> Result<(), String> {
    entry(provider)?.set_password(key.trim()).map_err(describe)
}

/// Removes the key for `provider`. Nothing to remove is fine.
pub fn remove(provider: Provider) -> Result<(), String> {
    match entry(provider)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(describe(err)),
    }
}

fn describe(err: keyring::Error) -> String {
    match err {
        keyring::Error::NoStorageAccess(_) => "the system keychain is locked or unavailable".into(),
        keyring::Error::PlatformFailure(err) => format!("the system keychain failed: {err}"),
        other => other.to_string(),
    }
}
