//! Credentials, kept in the system's own credential store. The interface never sees one.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::session::{Answer, Failure};

#[derive(Clone)]
pub struct Vault {
    /// Tests of a development build keep credentials in a folder instead.
    pub folder: Option<PathBuf>,
}

impl Vault {
    fn entry(name: &str) -> Answer<keyring::Entry> {
        keyring::Entry::new("Home Agents", name).map_err(|error| failure(&error))
    }

    pub fn load(&self, name: &str) -> Answer<Option<String>> {
        if let Some(folder) = &self.folder {
            return match fs::read_to_string(file(folder, name)) {
                Ok(token) => Ok(Some(token)),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(failure(&error)),
            };
        }
        match Self::entry(name)?.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(failure(&error)),
        }
    }

    pub fn save(&self, name: &str, token: &str) -> Answer<()> {
        if let Some(folder) = &self.folder {
            return fs::write(file(folder, name), token).map_err(|error| failure(&error));
        }
        Self::entry(name)?.set_password(token).map_err(|error| failure(&error))
    }

    pub fn remove(&self, name: &str) -> Answer<()> {
        if let Some(folder) = &self.folder {
            return match fs::remove_file(file(folder, name)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(failure(&error)),
                _ => Ok(()),
            };
        }
        match Self::entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(failure(&error)),
        }
    }
}

fn failure(error: &dyn std::error::Error) -> Failure {
    Failure::new("vault", format!("This device's credential store didn't answer: {error}"))
}

fn file(folder: &Path, name: &str) -> PathBuf {
    let name: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    folder.join(format!("{name}.credential"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_credential_is_kept_apart() {
        let folder = std::env::temp_dir().join(format!("home-agents-vault-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let vault = Vault { folder: Some(folder.clone()) };
        assert!(vault.load("http://one:1").unwrap().is_none());
        vault.save("http://one:1", "first").unwrap();
        vault.save("agent:2", "second").unwrap();
        assert_eq!(vault.load("http://one:1").unwrap().as_deref(), Some("first"));
        assert_eq!(vault.load("agent:2").unwrap().as_deref(), Some("second"));
        vault.remove("agent:2").unwrap();
        vault.remove("agent:2").unwrap();
        assert!(vault.load("agent:2").unwrap().is_none());
        fs::remove_dir_all(folder).unwrap();
    }
}
