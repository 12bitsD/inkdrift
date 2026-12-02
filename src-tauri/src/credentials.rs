use keyring::Entry;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

// OS keychain (macOS Keychain / Windows DPAPI / Secret Service) is the only
// production credential backend. When it is unavailable we refuse to store
// or read keys; there is no plaintext or reversible fallback.

#[derive(Debug, thiserror::Error)]
pub enum CredentialError {
    #[error("Secure credential storage is unavailable")]
    Unavailable,
    #[error("API key not found — re-enter it in settings")]
    NotFound,
}

pub type Result<T> = std::result::Result<T, CredentialError>;

pub trait CredentialBackend: Send + Sync {
    fn store(&self, profile_id: &Uuid, api_key: &str) -> Result<()>;
    fn read(&self, profile_id: &Uuid) -> Result<String>;
    fn delete(&self, profile_id: &Uuid) -> Result<()>;
}

pub struct KeyringBackend;

fn entry(profile_id: &Uuid) -> Result<Entry> {
    Entry::new("inkdrift", &profile_id.to_string())
        .map_err(|_| CredentialError::Unavailable)
}

impl CredentialBackend for KeyringBackend {
    fn store(&self, profile_id: &Uuid, api_key: &str) -> Result<()> {
        entry(profile_id)?
            .set_password(api_key)
            .map_err(|_| CredentialError::Unavailable)
    }

    fn read(&self, profile_id: &Uuid) -> Result<String> {
        match entry(profile_id)?.get_password() {
            Ok(key) => Ok(key),
            Err(keyring::Error::NoEntry) => Err(CredentialError::NotFound),
            Err(_) => Err(CredentialError::Unavailable),
        }
    }

    fn delete(&self, profile_id: &Uuid) -> Result<()> {
        match entry(profile_id)?.delete_credential() {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(CredentialError::Unavailable),
        }
    }
}

/// In-memory backend for tests only. Never wired into the app.
#[derive(Default)]
pub struct FakeBackend {
    keys: Mutex<HashMap<Uuid, String>>,
}

impl CredentialBackend for FakeBackend {
    fn store(&self, profile_id: &Uuid, api_key: &str) -> Result<()> {
        self.keys
            .lock()
            .unwrap()
            .insert(*profile_id, api_key.to_owned());
        Ok(())
    }

    fn read(&self, profile_id: &Uuid) -> Result<String> {
        self.keys
            .lock()
            .unwrap()
            .get(profile_id)
            .cloned()
            .ok_or(CredentialError::NotFound)
    }

    fn delete(&self, profile_id: &Uuid) -> Result<()> {
        self.keys.lock().unwrap().remove(profile_id);
        Ok(())
    }
}
