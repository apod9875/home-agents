//! Which server this device uses and its credential there. The interface never sees
//! the credential.

use std::{fs, path::PathBuf};

use ha_client::Client;
use ha_protocol::{Account, CreateAccount, LinkDevice, Me, RecoverAccount};
use serde::Serialize;
use tokio::sync::{Mutex, watch};

use crate::vault::Vault;

const DEFAULT_SERVER: &str = match option_env!("HA_DEFAULT_SERVER") {
    Some(address) => address,
    None => "http://localhost:8787",
};
const DEVICE_NAME: &str = if cfg!(windows) { "Windows PC" } else { "Computer" };

/// What the interface gets when something fails.
#[derive(Debug, Clone, Serialize)]
pub struct Failure {
    pub code: String,
    pub message: String,
}

impl Failure {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: sentence(&message.into()) }
    }
}

/// Errors from programs and libraries start in lower case, but the app shows them on their own.
pub fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

impl From<ha_client::Error> for Failure {
    fn from(error: ha_client::Error) -> Self {
        match error {
            ha_client::Error::Api { code, message, .. } => Self { code, message },
            ha_client::Error::Address(_) => Self::new("address", error.to_string()),
            _ => Self::new("network", error.to_string()),
        }
    }
}

pub type Answer<T> = Result<T, Failure>;

/// Who is using the app, for the interface.
#[derive(Debug, Clone, Serialize)]
pub struct Opened {
    pub server: String,
    pub account: Account,
}

#[derive(Clone)]
pub struct Active {
    pub client: Client,
    pub account_id: String,
}

pub struct Session {
    folder: PathBuf,
    vault: Vault,
    /// One change at a time, so a first launch can't create two accounts.
    changing: Mutex<()>,
    active: watch::Sender<Option<Active>>,
}

impl Session {
    pub fn new(folder: PathBuf, vault: Vault) -> Self {
        Self { folder, vault, changing: Mutex::new(()), active: watch::channel(None).0 }
    }

    pub fn watch(&self) -> watch::Receiver<Option<Active>> {
        self.active.subscribe()
    }

    pub fn client(&self) -> Answer<Client> {
        let active = self.active.borrow();
        active.as_ref().map(|active| active.client.clone()).ok_or_else(|| Failure::new("closed", "Not connected yet."))
    }

    pub fn server(&self) -> String {
        let saved = fs::read_to_string(self.folder.join("server.txt")).unwrap_or_default();
        if saved.trim().is_empty() { DEFAULT_SERVER.into() } else { saved.trim().into() }
    }

    /// Use the saved credential, or create an account on the first launch.
    pub async fn open(&self) -> Answer<Opened> {
        let _guard = self.changing.lock().await;
        let server = self.server();
        match self.vault.load(&server)? {
            Some(token) => self.activate(server, token).await,
            None => self.create(server).await,
        }
    }

    /// A new account, after this device was removed from its old one.
    pub async fn start_over(&self) -> Answer<Opened> {
        let _guard = self.changing.lock().await;
        self.create(self.server()).await
    }

    pub async fn link(&self, code: String) -> Answer<Opened> {
        let _guard = self.changing.lock().await;
        let server = self.server();
        let input = LinkDevice { code, device_name: Some(DEVICE_NAME.into()) };
        let session = Client::new(&server, None)?.link_device(&input).await?;
        self.keep(server, session.token).await
    }

    pub async fn recover(&self, recovery_key: String) -> Answer<Opened> {
        let _guard = self.changing.lock().await;
        let server = self.server();
        let input = RecoverAccount { recovery_key, device_name: Some(DEVICE_NAME.into()) };
        let session = Client::new(&server, None)?.recover_account(&input).await?;
        self.keep(server, session.token).await
    }

    /// Change the server. The credential for the old one stays saved for a way back.
    pub async fn use_server(&self, address: &str) -> Answer<Opened> {
        let _guard = self.changing.lock().await;
        let server = address.trim().trim_end_matches('/').to_owned();
        Client::new(&server, None)?;
        let opened = match self.vault.load(&server)? {
            Some(token) => self.activate(server.clone(), token).await?,
            None => self.create(server.clone()).await?,
        };
        fs::write(self.folder.join("server.txt"), &server)
            .map_err(|error| Failure::new("disk", format!("The address couldn't be saved: {error}")))?;
        Ok(opened)
    }

    async fn create(&self, server: String) -> Answer<Opened> {
        let input = CreateAccount { name: None, device_name: Some(DEVICE_NAME.into()) };
        let session = Client::new(&server, None)?.create_account(&input).await?;
        self.keep(server, session.token).await
    }

    async fn keep(&self, server: String, token: String) -> Answer<Opened> {
        self.vault.save(&server, &token)?;
        self.activate(server, token).await
    }

    async fn activate(&self, server: String, token: String) -> Answer<Opened> {
        let client = Client::new(&server, Some(token))?;
        let account = match client.me().await {
            Ok(Me::Person { account }) => account,
            Ok(Me::Agent { .. }) => return Err(Failure::new("unauthorized", "This credential belongs to an agent.")),
            Err(error) => return Err(error.into()),
        };
        self.active.send_replace(Some(Active { client, account_id: account.id.clone() }));
        Ok(Opened { server, account })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_keeps_the_servers_own_words() {
        let error = ha_client::Client::new("localhost", None).unwrap_err();
        assert_eq!(Failure::from(error).code, "address");
    }
}
