//! The Jira API token's place outside config.json: Windows Credential Manager.
//!
//! `backend/agentflow/secret_store.py` reads and writes the same entries, so the entry name, the
//! user name and the blob encoding here are a contract between the two backends (checked by
//! `contract/test_jira_settings.py`):
//!
//! - one generic credential per config.json, named by [`jira_entry`];
//! - its user name is the origin of the Jira site the token belongs to, and the token is used only
//!   for that origin, so changing `jira.baseUrl` never sends a saved token to another host;
//! - its blob is the token in UTF-8.

use std::path::Path;

use thiserror::Error;

/// A saved token and the Jira site it may be sent to.
#[derive(Clone, PartialEq, Eq)]
pub struct Credential {
    /// The site's origin, as [`site_origin`] gives it.
    pub site: String,
    pub token: String,
}

impl std::fmt::Debug for Credential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credential").field("site", &self.site).finish_non_exhaustive()
    }
}

#[derive(Debug, Error)]
#[error("{0}")]
pub struct SecretError(pub String);

pub trait SecretStore: Send + Sync {
    /// Whether this machine has a store at all. Without one, the token stays in config.json.
    fn available(&self) -> bool;
    fn load(&self, entry: &str) -> Result<Option<Credential>, SecretError>;
    fn save(&self, entry: &str, credential: &Credential) -> Result<(), SecretError>;
    /// Deleting an entry that does not exist succeeds.
    fn delete(&self, entry: &str) -> Result<(), SecretError>;
}

/// The entry holding the Jira token of the instance configured by `config_file`.
pub fn jira_entry(config_file: &Path) -> String {
    let path = crate::paths::py_str(&crate::paths::resolve(config_file));
    format!("AgentFlow/Jira/{}", if cfg!(windows) { path.to_lowercase() } else { path })
}

/// `https://host[:port]` of a Jira base URL, or None when it is not a usable URL.
pub fn site_origin(base_url: &str) -> Option<String> {
    let url = url::Url::parse(base_url.trim()).ok()?;
    url.host_str()?;
    Some(url.origin().ascii_serialization())
}

/// The saved token for `config_file`, when it belongs to the site at `base_url`.
pub fn saved_token(
    store: &dyn SecretStore,
    config_file: &Path,
    base_url: Option<&str>,
) -> Result<Option<String>, SecretError> {
    let Some(site) = base_url.and_then(site_origin) else { return Ok(None) };
    let saved = store.load(&jira_entry(config_file))?;
    Ok(saved.filter(|c| c.site == site && !c.token.is_empty()).map(|c| c.token))
}

/// For systems without a credential store, and tests that must not touch the real one.
pub struct NoSecretStore;

impl SecretStore for NoSecretStore {
    fn available(&self) -> bool {
        false
    }
    fn load(&self, _entry: &str) -> Result<Option<Credential>, SecretError> {
        Ok(None)
    }
    fn save(&self, _entry: &str, _credential: &Credential) -> Result<(), SecretError> {
        Err(SecretError("This system has no credential store AgentFlow can use".into()))
    }
    fn delete(&self, _entry: &str) -> Result<(), SecretError> {
        Ok(())
    }
}

/// The credential store of this operating system.
#[cfg(not(windows))]
pub fn os_store() -> std::sync::Arc<dyn SecretStore> {
    std::sync::Arc::new(NoSecretStore)
}

/// The credential store of this operating system.
#[cfg(windows)]
pub fn os_store() -> std::sync::Arc<dyn SecretStore> {
    std::sync::Arc::new(windows::CredentialManager)
}

#[cfg(windows)]
mod windows {
    use super::{Credential, SecretError, SecretStore};
    use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, GetLastError};
    use windows_sys::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
    };

    pub struct CredentialManager;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    fn failure(action: &str, code: u32) -> SecretError {
        let reason = std::io::Error::from_raw_os_error(code as i32);
        SecretError(format!("Could not {action} the Jira token in Windows Credential Manager: {reason}"))
    }

    impl SecretStore for CredentialManager {
        fn available(&self) -> bool {
            true
        }

        fn load(&self, entry: &str) -> Result<Option<Credential>, SecretError> {
            let name = wide(entry);
            let mut found: *mut CREDENTIALW = std::ptr::null_mut();
            // SAFETY: `name` is NUL-terminated and outlives the call; `found` receives a buffer
            // that is only read while valid and freed once below.
            unsafe {
                if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) == 0 {
                    return match GetLastError() {
                        ERROR_NOT_FOUND => Ok(None),
                        code => Err(failure("read", code)),
                    };
                }
                let credential = &*found;
                let blob = match credential.CredentialBlobSize {
                    0 => Vec::new(),
                    size => std::slice::from_raw_parts(credential.CredentialBlob, size as usize).to_vec(),
                };
                let mut site = Vec::new();
                if !credential.UserName.is_null() {
                    let mut next = credential.UserName;
                    while *next != 0 {
                        site.push(*next);
                        next = next.add(1);
                    }
                }
                CredFree(found.cast());
                let token = String::from_utf8(blob)
                    .map_err(|_| SecretError("The Jira token in Windows Credential Manager is unreadable".into()))?;
                Ok(Some(Credential { site: String::from_utf16_lossy(&site), token }))
            }
        }

        fn save(&self, entry: &str, credential: &Credential) -> Result<(), SecretError> {
            let mut name = wide(entry);
            let mut site = wide(&credential.site);
            let mut blob = credential.token.clone().into_bytes();
            // SAFETY: every pointer refers to a local buffer that outlives the call, and all-zero
            // is a valid CREDENTIALW.
            unsafe {
                let mut record: CREDENTIALW = std::mem::zeroed();
                record.Type = CRED_TYPE_GENERIC;
                record.TargetName = name.as_mut_ptr();
                record.CredentialBlobSize = blob.len() as u32;
                record.CredentialBlob = blob.as_mut_ptr();
                record.Persist = CRED_PERSIST_LOCAL_MACHINE;
                record.UserName = site.as_mut_ptr();
                if CredWriteW(&record, 0) == 0 {
                    return Err(failure("save", GetLastError()));
                }
            }
            Ok(())
        }

        fn delete(&self, entry: &str) -> Result<(), SecretError> {
            let name = wide(entry);
            // SAFETY: `name` is NUL-terminated and outlives the call.
            unsafe {
                if CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) == 0 {
                    let code = GetLastError();
                    if code != ERROR_NOT_FOUND {
                        return Err(failure("delete", code));
                    }
                }
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins_ignore_paths_case_and_the_default_port() {
        let site = Some("https://x.atlassian.net".to_string());
        assert_eq!(site_origin("https://X.Atlassian.net/jira/"), site);
        assert_eq!(site_origin("https://x.atlassian.net:443"), site);
        assert_ne!(site_origin("https://x.atlassian.net:8443"), site);
        assert_ne!(site_origin("https://x.atlassian.net.evil.example"), site);
        assert_eq!(site_origin("not a url"), None);
    }

    #[cfg(windows)]
    #[test]
    fn one_config_file_has_one_entry_however_its_path_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Config.json");
        std::fs::write(&file, "{}").unwrap();
        let entry = jira_entry(&file);
        assert_eq!(jira_entry(&file.canonicalize().unwrap()), entry, "the desktop saves verbatim paths");
        assert_eq!(jira_entry(Path::new(&file.to_string_lossy().to_uppercase())), entry);
        assert_ne!(jira_entry(&dir.path().join("other.json")), entry);
    }

    #[cfg(windows)]
    #[test]
    fn credential_manager_round_trips_replaces_and_deletes() {
        let store = os_store();
        let entry = format!("AgentFlow/test/{}", uuid::Uuid::new_v4());
        let first = Credential { site: "https://a.example".into(), token: "tökén".into() };
        let second = Credential { site: "https://b.example".into(), token: "second".into() };
        let saved = store.save(&entry, &first).and_then(|()| store.load(&entry));
        let replaced = store.save(&entry, &second).and_then(|()| store.load(&entry));
        store.delete(&entry).unwrap(); // before asserting, so a failure leaves nothing behind
        assert_eq!(saved.unwrap(), Some(first));
        assert_eq!(replaced.unwrap(), Some(second));
        assert_eq!(store.load(&entry).unwrap(), None);
        store.delete(&entry).unwrap();
    }

    #[test]
    fn debug_output_never_shows_the_token() {
        let shown = format!("{:?}", Credential { site: "https://a.example".into(), token: "hidden".into() });
        assert!(shown.contains("a.example") && !shown.contains("hidden"));
    }
}
