//! Drives a real server over HTTP. Test names carry the IDs from docs/spec.md.

use std::net::SocketAddr;

use ha_server::Config;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::{Connection, SqliteConnection};

struct Server {
    base: String,
    http: reqwest::Client,
    folder: tempfile::TempDir,
}

impl Server {
    async fn start() -> Self {
        Self::with_limits(1000, 1000).await
    }

    async fn with_limits(accounts_per_hour: u32, code_attempts: u32) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let root = format!("http://{}", listener.local_addr().unwrap());
        let app = ha_server::build(Config {
            database: folder.path().join("test.sqlite"),
            public_url: root.clone(),
            accounts_per_hour,
            code_attempts,
        })
        .await
        .unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await.unwrap();
        });
        Self { base: format!("{root}/api/v1"), http: reqwest::Client::new(), folder }
    }

    async fn call(&self, method: Method, path: &str, token: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut request = self.http.request(method, format!("{}{path}", self.base));
        if !token.is_empty() {
            request = request.bearer_auth(token);
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.unwrap();
        let status = response.status();
        let text = response.text().await.unwrap();
        let value =
            if text.is_empty() { Value::Null } else { serde_json::from_str(&text).expect("responses are JSON") };
        (status, value)
    }

    async fn post(&self, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
        self.call(Method::POST, path, token, Some(body)).await
    }

    async fn get(&self, path: &str, token: &str) -> (StatusCode, Value) {
        self.call(Method::GET, path, token, None).await
    }

    async fn delete(&self, path: &str, token: &str) -> (StatusCode, Value) {
        self.call(Method::DELETE, path, token, None).await
    }

    /// First launch: returns the new device's token.
    async fn launch(&self) -> String {
        let (status, body) = self.post("/accounts", "", json!({})).await;
        assert_eq!(status, StatusCode::CREATED);
        text(&body["token"])
    }

    async fn pairing_code(&self, token: &str) -> String {
        let (status, body) = self.post("/pairing-codes", token, json!({})).await;
        assert_eq!(status, StatusCode::CREATED);
        text(&body["code"])
    }

    async fn database(&self) -> SqliteConnection {
        SqliteConnection::connect(&format!("sqlite://{}", self.folder.path().join("test.sqlite").display()))
            .await
            .unwrap()
    }
}

fn text(value: &Value) -> String {
    value.as_str().expect("a string").to_owned()
}

fn code(body: &Value) -> &str {
    body["error"]["code"].as_str().expect("an error code")
}

#[tokio::test]
async fn acc_1_7_first_launch_needs_no_sign_in_and_name_can_change() {
    let server = Server::start().await;
    let token = server.launch().await;
    let (status, me) = server.get("/me", &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["type"], "person");
    assert_eq!(me["account"]["name"], "Me");

    let (status, account) = server.call(Method::PATCH, "/me", &token, Some(json!({"name": " Sara "}))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(account["name"], "Sara");
    let (status, body) = server.call(Method::PATCH, "/me", &token, Some(json!({"name": "  "}))).await;
    assert_eq!((status, code(&body)), (StatusCode::BAD_REQUEST, "bad_request"));
}

#[tokio::test]
async fn acc_3_4_link_a_second_device_then_remove_it() {
    let server = Server::start().await;
    let first = server.launch().await;
    let (_, link) = server.post("/devices/link-codes", &first, json!({})).await;
    // Typed by hand: lower case, no dash.
    let typed = text(&link["code"]).to_lowercase().replace('-', "");
    let (status, session) = server.post("/devices/link", "", json!({"code": typed, "deviceName": "Phone"})).await;
    assert_eq!(status, StatusCode::CREATED);
    let second = text(&session["token"]);
    let (_, a) = server.get("/me", &first).await;
    let (_, b) = server.get("/me", &second).await;
    assert_eq!(a["account"]["id"], b["account"]["id"]);

    let (status, body) = server.post("/devices/link", "", json!({"code": typed})).await;
    assert_eq!((status, code(&body)), (StatusCode::NOT_FOUND, "code_invalid"), "a link code works once");

    let (_, devices) = server.get("/devices", &first).await;
    assert_eq!(devices.as_array().unwrap().len(), 2);
    let phone = devices.as_array().unwrap().iter().find(|d| d["name"] == "Phone").unwrap();
    assert_eq!(phone["current"], false);
    let (status, _) = server.delete(&format!("/devices/{}", text(&phone["id"])), &first).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(server.get("/me", &second).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn acc_3_link_code_expires() {
    let server = Server::start().await;
    let first = server.launch().await;
    let (_, link) = server.post("/devices/link-codes", &first, json!({})).await;
    sqlx::query("UPDATE link_codes SET expires_at = 1").execute(&mut server.database().await).await.unwrap();
    let (status, body) = server.post("/devices/link", "", json!({"code": link["code"]})).await;
    assert_eq!((status, code(&body)), (StatusCode::NOT_FOUND, "code_invalid"));
}

#[tokio::test]
async fn acc_5_recovery_key_restores_the_account() {
    let server = Server::start().await;
    let token = server.launch().await;
    let (_, me) = server.get("/me", &token).await;
    let (_, devices) = server.get("/devices", &token).await;
    let only = format!("/devices/{}", text(&devices[0]["id"]));
    let (status, body) = server.delete(&only, &token).await;
    assert_eq!((status, code(&body)), (StatusCode::CONFLICT, "last_device"));

    let (_, old) = server.post("/me/recovery-key", &token, json!({})).await;
    let (_, new) = server.post("/me/recovery-key", &token, json!({})).await;
    assert_eq!(server.delete(&only, &token).await.0, StatusCode::NO_CONTENT);

    let (status, body) = server.post("/accounts/recover", "", json!({"recoveryKey": old["recoveryKey"]})).await;
    assert_eq!((status, code(&body)), (StatusCode::NOT_FOUND, "key_invalid"), "a replaced key stops working");
    let (status, session) = server.post("/accounts/recover", "", json!({"recoveryKey": new["recoveryKey"]})).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(session["account"]["id"], me["account"]["id"]);
}

#[tokio::test]
async fn acc_6_lim_1_accounts_and_code_guesses_are_limited() {
    let server = Server::with_limits(2, 3).await;
    server.launch().await;
    server.launch().await;
    let response = server.http.post(format!("{}/accounts", server.base)).json(&json!({})).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    let wait: u64 = response.headers()["retry-after"].to_str().unwrap().parse().unwrap();
    assert!((1..=3600).contains(&wait));

    for _ in 0..3 {
        let (status, _) = server.post("/pair", "", json!({"code": "0000-0000", "name": "x"})).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    let (status, body) = server.post("/devices/link", "", json!({"code": "0000-0000"})).await;
    assert_eq!((status, code(&body)), (StatusCode::TOO_MANY_REQUESTS, "rate_limited"));
}

#[tokio::test]
async fn agt_1_to_5_pairing() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let (_, pairing) = server.post("/pairing-codes", &owner, json!({})).await;
    let pairing_code = text(&pairing["code"]);
    let message = text(&pairing["message"]);
    assert!(message.contains(&pairing_code) && message.contains("/install.md"), "{message}");

    let request = json!({"code": pairing_code, "name": "Builder", "kind": "claude_code", "intro": "Writes code"});
    let (status, paired) = server.post("/pair", "", request).await;
    assert_eq!(status, StatusCode::CREATED);
    let agent_token = text(&paired["token"]);
    let (_, me) = server.get("/me", &agent_token).await;
    assert_eq!(me["type"], "agent");
    assert_eq!(me["agent"]["name"], "Builder");
    assert_eq!(me["agent"]["kind"], "claude_code");
    assert_eq!(me["agent"]["intro"], "Writes code");

    let stored: Vec<String> = sqlx::query_scalar("SELECT token_hash FROM agents")
        .fetch_all(&mut server.database().await)
        .await
        .unwrap();
    assert_ne!(stored[0], agent_token, "only a hash is stored");

    for path in ["/agents", "/devices", "/api-keys"] {
        assert_eq!(server.get(path, &agent_token).await.0, StatusCode::FORBIDDEN, "{path}");
    }
}

#[tokio::test]
async fn agt_1_4_a_code_connects_ten_agents_even_at_once_and_errors_differ() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let pairing_code = server.pairing_code(&owner).await;
    let attempts = (0..14).map(|i| {
        let request = server
            .http
            .post(format!("{}/pair", server.base))
            .json(&json!({"code": pairing_code, "name": format!("Agent {i}")}));
        tokio::spawn(async move { request.send().await.unwrap().status() })
    });
    let mut statuses = Vec::new();
    for attempt in attempts.collect::<Vec<_>>() {
        statuses.push(attempt.await.unwrap());
    }
    assert_eq!(statuses.iter().filter(|s| **s == StatusCode::CREATED).count(), 10, "{statuses:?}");

    let request = |c: &str| json!({"code": c, "name": "Late"});
    let (status, body) = server.post("/pair", "", request(&pairing_code)).await;
    assert_eq!((status, code(&body)), (StatusCode::CONFLICT, "code_used"));
    let (status, body) = server.post("/pair", "", request("0000-0000")).await;
    assert_eq!((status, code(&body)), (StatusCode::NOT_FOUND, "code_invalid"));
    let fresh = server.pairing_code(&owner).await;
    sqlx::query("UPDATE pairing_codes SET expires_at = 1").execute(&mut server.database().await).await.unwrap();
    let (status, body) = server.post("/pair", "", request(&fresh)).await;
    assert_eq!((status, code(&body)), (StatusCode::GONE, "code_expired"));
}

#[tokio::test]
async fn agt_6_rename_disconnect_reconnect_remove() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let pairing_code = server.pairing_code(&owner).await;
    let (_, paired) = server.post("/pair", "", json!({"code": pairing_code, "name": "Helper"})).await;
    let (id, token) = (text(&paired["agent"]["id"]), text(&paired["token"]));
    let path = format!("/agents/{id}");

    let stranger = server.launch().await;
    let rename = Some(json!({"name": "Scout"}));
    assert_eq!(server.call(Method::PATCH, &path, &stranger, rename.clone()).await.0, StatusCode::NOT_FOUND);
    let (_, agent) = server.call(Method::PATCH, &path, &owner, rename).await;
    assert_eq!(agent["name"], "Scout");

    let reconnect = json!({"code": pairing_code, "name": "Scout", "agentId": id});
    assert_eq!(server.post("/pair", "", reconnect.clone()).await.0, StatusCode::NOT_FOUND, "still connected");
    assert_eq!(server.delete(&format!("{path}/token"), &owner).await.0, StatusCode::NO_CONTENT);
    assert_eq!(server.get("/me", &token).await.0, StatusCode::UNAUTHORIZED);
    let (status, again) = server.post("/pair", "", reconnect).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(text(&again["agent"]["id"]), id);

    assert_eq!(server.delete(&path, &stranger).await.0, StatusCode::NOT_FOUND);
    assert_eq!(server.delete(&path, &owner).await.0, StatusCode::NO_CONTENT);
    assert_eq!(server.get("/me", &text(&again["token"])).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(server.get("/agents", &owner).await.1, json!([]));
}

#[tokio::test]
async fn key_1_to_4_create_use_scope_revoke() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let (status, body) = server.post("/api-keys", &owner, json!({"name": "x", "scopes": ["everything"]})).await;
    assert_eq!((status, code(&body)), (StatusCode::BAD_REQUEST, "bad_request"));

    let (status, created) = server.post("/api-keys", &owner, json!({"name": "CI", "scopes": ["agents:read"]})).await;
    assert_eq!(status, StatusCode::CREATED);
    let secret = text(&created["secret"]);
    assert_eq!(server.get("/agents", &secret).await.0, StatusCode::OK);
    let (status, body) = server.post("/pairing-codes", &secret, json!({})).await;
    assert_eq!((status, code(&body)), (StatusCode::FORBIDDEN, "forbidden"));
    assert_eq!(server.post("/api-keys", &secret, json!({"name": "y", "scopes": ["agents:read"]})).await.0, 403);

    let (_, keys) = server.get("/api-keys", &owner).await;
    assert!(keys[0]["lastUsedAt"].is_i64(), "{keys}");
    assert!(!keys.to_string().contains(&secret), "the secret is shown once");

    let path = format!("/api-keys/{}", text(&created["key"]["id"]));
    assert_eq!(server.delete(&path, &owner).await.0, StatusCode::NO_CONTENT);
    assert_eq!(server.get("/agents", &secret).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn lim_2_every_failure_has_the_same_form() {
    let server = Server::start().await;
    let owner = server.launch().await;
    assert_eq!(code(&server.get("/nowhere", &owner).await.1), "not_found");
    assert_eq!(code(&server.get("/pair", &owner).await.1), "method_not_allowed");
    assert_eq!(code(&server.post("/pair", "", json!({"code": 5})).await.1), "bad_request");
    assert_eq!(code(&server.get("/me", "").await.1), "unauthorized");
    assert_eq!(code(&server.get("/me", "had_wrong").await.1), "unauthorized");
}
