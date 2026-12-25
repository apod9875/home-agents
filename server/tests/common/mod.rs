//! A real server on a free port, with a temporary database.
#![allow(dead_code, reason = "each test file uses part of this")]

mod contract;

use std::net::SocketAddr;

use ha_server::Config;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

pub struct Server {
    pub base: String,
    pub http: reqwest::Client,
    pub folder: tempfile::TempDir,
}

impl Server {
    pub async fn start() -> Self {
        Self::with(|_| {}).await
    }

    /// Limits are out of the way unless a test sets them.
    pub async fn with(adjust: impl FnOnce(&mut Config)) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let root = format!("http://{}", listener.local_addr().unwrap());
        let mut config = Config::new(folder.path().join("test.sqlite"), root.clone());
        config.accounts_per_hour = 1000;
        config.code_attempts = 1000;
        adjust(&mut config);
        let app = ha_server::build(config).await.unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await.unwrap();
        });
        Self { base: format!("{root}/api/v1"), http: reqwest::Client::new(), folder }
    }

    pub async fn call(&self, method: Method, path: &str, token: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut request = self.http.request(method.clone(), format!("{}{path}", self.base));
        if !token.is_empty() {
            request = request.bearer_auth(token);
        }
        if let Some(body) = &body {
            request = request.json(body);
        }
        let response = request.send().await.unwrap();
        let status = response.status();
        let text = response.text().await.unwrap();
        let value =
            if text.is_empty() { Value::Null } else { serde_json::from_str(&text).expect("responses are JSON") };
        contract::verify(&method, path, body.as_ref(), status, &value);
        (status, value)
    }

    pub async fn post(&self, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
        self.call(Method::POST, path, token, Some(body)).await
    }

    pub async fn get(&self, path: &str, token: &str) -> (StatusCode, Value) {
        self.call(Method::GET, path, token, None).await
    }

    pub async fn delete(&self, path: &str, token: &str) -> (StatusCode, Value) {
        self.call(Method::DELETE, path, token, None).await
    }

    /// First launch: returns the new device's token.
    pub async fn launch(&self) -> String {
        let (status, body) = self.post("/accounts", "", json!({})).await;
        assert_eq!(status, StatusCode::CREATED);
        text(&body["token"])
    }

    pub async fn pairing_code(&self, token: &str) -> String {
        let (status, body) = self.post("/pairing-codes", token, json!({})).await;
        assert_eq!(status, StatusCode::CREATED);
        text(&body["code"])
    }

    /// Pair one agent and return its id and token.
    pub async fn agent(&self, owner: &str, name: &str) -> (String, String) {
        let pairing = self.pairing_code(owner).await;
        let (status, paired) = self.post("/pair", "", json!({"code": pairing, "name": name})).await;
        assert_eq!(status, StatusCode::CREATED);
        (text(&paired["agent"]["id"]), text(&paired["token"]))
    }

    pub async fn database(&self) -> SqliteConnection {
        let options = SqliteConnectOptions::new().filename(self.folder.path().join("test.sqlite"));
        SqliteConnection::connect_with(&options).await.unwrap()
    }
}

pub fn text(value: &Value) -> String {
    value.as_str().expect("a string").to_owned()
}

pub fn code(body: &Value) -> &str {
    body["error"]["code"].as_str().expect("an error code")
}
