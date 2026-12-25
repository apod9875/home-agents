//! HTTP client for the Home Agents server, used by the `ha` command and the
//! Windows app.

#[cfg(feature = "listen")]
pub mod listen;
#[cfg(feature = "live")]
pub mod live;

use std::time::Duration;

use ha_protocol::{
    Attachment, Chat, CreateAccount, CreateChat, ErrorBody, Inbox, LinkDevice, Me, MessagePage, Pair, Paired,
    PairingCode, RecoverAccount, SendMessage, Sent, Session,
};
pub use reqwest::Method as HttpMethod;
use reqwest::{
    Method, RequestBuilder, StatusCode, Url,
    header::{CONTENT_TYPE, RETRY_AFTER},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

/// Longer than the longest inbox wait the server allows.
const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{message}")]
    Api { status: StatusCode, code: String, message: String, retry_after: Option<Duration> },
    #[error("The server address isn't valid: {0}")]
    Address(String),
    #[error("Couldn't reach the server: {0}")]
    Network(#[from] reqwest::Error),
    #[error("The server sent an answer this version doesn't understand: {0}")]
    Answer(#[from] serde_json::Error),
    #[cfg(feature = "live")]
    #[error("The live connection failed: {0}")]
    Live(#[from] Box<tokio_tungstenite::tungstenite::Error>),
}

impl Error {
    /// True when the credential itself was refused, so trying again is pointless.
    pub fn is_unauthorized(&self) -> bool {
        matches!(self, Self::Api { status, .. } if *status == StatusCode::UNAUTHORIZED)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    server: Url,
    token: Option<String>,
}

impl Client {
    pub fn new(server: &str, token: Option<String>) -> Result<Self> {
        let server = Url::parse(server).map_err(|error| Error::Address(error.to_string()))?;
        if !matches!(server.scheme(), "http" | "https") || server.host_str().is_none() {
            return Err(Error::Address("it must start with http:// or https://".into()));
        }
        let http = reqwest::Client::builder().timeout(TIMEOUT).build()?;
        Ok(Self { http, server, token })
    }

    pub fn server(&self) -> &Url {
        &self.server
    }

    /// Path parts are escaped, so an id can never point at another address.
    fn request(&self, method: Method, path: &[&str]) -> Result<RequestBuilder> {
        let mut url = self.server.clone();
        url.path_segments_mut()
            .map_err(|()| Error::Address("it can't have a path".into()))?
            .pop_if_empty()
            .extend(["api", "v1"])
            .extend(path);
        let request = self.http.request(method, url);
        Ok(match &self.token {
            Some(token) => request.bearer_auth(token),
            None => request,
        })
    }

    async fn read<T: DeserializeOwned>(request: RequestBuilder) -> Result<T> {
        Ok(serde_json::from_slice(&Self::read_bytes(request).await?)?)
    }

    async fn read_bytes(request: RequestBuilder) -> Result<Vec<u8>> {
        let response = request.send().await?;
        let status = response.status();
        let retry_after = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|value| value.to_str().ok()?.parse().ok())
            .map(Duration::from_secs);
        let body = response.bytes().await?;
        if status.is_success() {
            return Ok(body.into());
        }
        let (code, message) = match serde_json::from_slice::<ErrorBody>(&body) {
            Ok(body) => (body.error.code, body.error.message),
            Err(_) => ("unknown".into(), format!("The server answered {status}.")),
        };
        Err(Error::Api { status, code, message, retry_after })
    }

    async fn get<T: DeserializeOwned>(&self, path: &[&str]) -> Result<T> {
        Self::read(self.request(Method::GET, path)?).await
    }

    async fn post<T: DeserializeOwned>(&self, path: &[&str], body: &impl Serialize) -> Result<T> {
        Self::read(self.request(Method::POST, path)?.json(body)).await
    }

    /// Any other call, with the answer as it is. An empty answer is `null`.
    pub async fn call(
        &self,
        method: Method,
        path: &[&str],
        query: &[(String, String)],
        body: Option<&Value>,
    ) -> Result<Value> {
        let mut request = self.request(method, path)?.query(query);
        if let Some(body) = body {
            request = request.json(body);
        }
        let answer = Self::read_bytes(request).await?;
        if answer.is_empty() { Ok(Value::Null) } else { Ok(serde_json::from_slice(&answer)?) }
    }

    pub async fn link_device(&self, input: &LinkDevice) -> Result<Session> {
        self.post(&["devices", "link"], input).await
    }

    pub async fn recover_account(&self, input: &RecoverAccount) -> Result<Session> {
        self.post(&["accounts", "recover"], input).await
    }

    pub async fn create_account(&self, input: &CreateAccount) -> Result<Session> {
        self.post(&["accounts"], input).await
    }

    pub async fn me(&self) -> Result<Me> {
        self.get(&["me"]).await
    }

    pub async fn new_pairing_code(&self) -> Result<PairingCode> {
        self.post(&["pairing-codes"], &()).await
    }

    pub async fn pair(&self, input: &Pair) -> Result<Paired> {
        self.post(&["pair"], input).await
    }

    pub async fn chats(&self) -> Result<Vec<Chat>> {
        self.get(&["chats"]).await
    }

    pub async fn create_chat(&self, input: &CreateChat) -> Result<Chat> {
        self.post(&["chats"], input).await
    }

    /// The newest messages before `before`, oldest first.
    pub async fn history(&self, chat: &str, before: Option<i64>, limit: u32) -> Result<MessagePage> {
        let request = self.request(Method::GET, &["chats", chat, "messages"])?;
        Self::read(request.query(&[("before", before)]).query(&[("limit", limit)])).await
    }

    pub async fn send_message(&self, chat: &str, input: &SendMessage) -> Result<Sent> {
        self.post(&["chats", chat, "messages"], input).await
    }

    /// Upload a file. It reaches a chat once a message names its id.
    pub async fn upload(&self, name: &str, mime: &str, bytes: Vec<u8>) -> Result<Attachment> {
        let request = self.request(Method::POST, &["uploads"])?.query(&[("name", name)]);
        Self::read(request.header(CONTENT_TYPE, mime).body(bytes)).await
    }

    pub async fn download(&self, id: &str) -> Result<Vec<u8>> {
        Self::read_bytes(self.request(Method::GET, &["uploads", id])?).await
    }

    /// Wait up to `wait` for messages. `since` confirms everything up to that cursor.
    pub async fn inbox(&self, since: Option<i64>, wait: Duration) -> Result<Inbox> {
        let request = self.request(Method::GET, &["inbox"])?;
        Self::read(request.query(&[("since", since)]).query(&[("wait", wait.as_secs())])).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_checked_and_ids_are_escaped() {
        for bad in ["", "localhost:8787", "file:///etc/hosts", "ftp://example.com"] {
            assert!(matches!(Client::new(bad, None), Err(Error::Address(_))), "{bad}");
        }
        for server in ["http://localhost:8787", "http://localhost:8787/"] {
            let client = Client::new(server, None).unwrap();
            let request = client.request(Method::GET, &["chats", "../me?x"]).unwrap().build().unwrap();
            assert_eq!(request.url().as_str(), "http://localhost:8787/api/v1/chats/..%2Fme%3Fx");
        }
    }
}
