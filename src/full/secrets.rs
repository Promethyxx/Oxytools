//! API keys, kept in the credential store of the system and never in a file.

const SERVICE: &str = "Oxytools";
pub(crate) const TMDB: &str = "TMDB_API_KEY";
pub(crate) const FANART: &str = "FANART_API_KEY";

#[cfg(test)]
pub(crate) use memory::{get, set};
#[cfg(not(test))]
pub(crate) use system::{get, set};

#[cfg(not(test))]
mod system {
    use super::SERVICE;

    fn entry(name: &str) -> Result<keyring::v1::Entry, String> {
        keyring::v1::Entry::new(SERVICE, name).map_err(|e| e.to_string())
    }

    pub(crate) fn get(name: &str) -> Option<String> {
        match entry(name).map(|e| e.get_password()) {
            Ok(Ok(value)) => Some(value),
            Ok(Err(keyring::v1::Error::NoEntry)) => None,
            Ok(Err(e)) => {
                crate::log_warn(&format!("secrets: {name} not read | {e}"));
                None
            }
            Err(e) => {
                crate::log_warn(&format!("secrets: {name} not read | {e}"));
                None
            }
        }
    }

    /// An empty value removes the key.
    pub(crate) fn set(name: &str, value: &str) -> Result<(), String> {
        let entry = entry(name)?;
        if value.is_empty() {
            return match entry.delete_credential() {
                Ok(()) | Err(keyring::v1::Error::NoEntry) => Ok(()),
                Err(e) => Err(e.to_string()),
            };
        }
        entry.set_password(value).map_err(|e| e.to_string())
    }
}

/// Tests never touch the store of the machine running them.
#[cfg(test)]
mod memory {
    use super::SERVICE;
    use std::cell::RefCell;
    use std::collections::HashMap;

    thread_local!(static KEYS: RefCell<HashMap<String, String>> = RefCell::default());

    pub(crate) fn get(name: &str) -> Option<String> {
        KEYS.with_borrow(|keys| keys.get(&format!("{SERVICE}/{name}")).cloned())
    }

    pub(crate) fn set(name: &str, value: &str) -> Result<(), String> {
        KEYS.with_borrow_mut(|keys| {
            let name = format!("{SERVICE}/{name}");
            if value.is_empty() {
                keys.remove(&name);
            } else {
                keys.insert(name, value.to_string());
            }
        });
        Ok(())
    }
}
