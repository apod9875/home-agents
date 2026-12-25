//! One story, played with the real `ha-server` and `ha` programs: two people, three
//! agents, a server restart in the middle, and everything still there afterwards.

use std::{
    path::{Path, PathBuf},
    process::{Output, Stdio},
    time::Duration,
};

use futures_util::StreamExt;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::{
    net::TcpStream,
    process::{Child, Command},
    time::{sleep, timeout},
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message as Frame, client::IntoClientRequest},
};

/// A built program, from the nearest folder above this test that has it.
fn program(name: &str) -> PathBuf {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let tests = std::env::current_exe().unwrap();
    let found = tests.ancestors().skip(1).map(|folder| folder.join(&file)).find(|path| path.is_file());
    found.expect("build it first: cargo build --workspace")
}

struct World {
    folder: tempfile::TempDir,
    address: String,
    http: reqwest::Client,
}

impl World {
    /// Start the server program and wait until it answers.
    async fn serve(&self) -> Child {
        let server = Command::new(program("ha-server"))
            .env("HA_ADDR", self.address.trim_start_matches("http://"))
            .env("HA_DB", self.folder.path().join("data/story.sqlite"))
            .env_remove("HA_PUBLIC_URL")
            .env_remove("HA_FILES")
            .stdout(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        for _ in 0..100 {
            if self.http.get(format!("{}/healthz", self.address)).send().await.is_ok() {
                return server;
            }
            sleep(Duration::from_millis(100)).await;
        }
        panic!("the server didn't start within 10 seconds");
    }

    async fn call(&self, method: Method, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
        let mut request = self.http.request(method.clone(), format!("{}/api/v1{path}", self.address));
        if !token.is_empty() {
            request = request.bearer_auth(token);
        }
        if method != Method::GET {
            request = request.json(&body);
        }
        let response = request.send().await.unwrap();
        let status = response.status();
        (status, serde_json::from_str(&response.text().await.unwrap()).unwrap_or(Value::Null))
    }

    async fn post(&self, path: &str, token: &str, body: Value) -> Value {
        let (status, answer) = self.call(Method::POST, path, token, body).await;
        assert!(status.is_success(), "POST {path}: {status} {answer}");
        answer
    }

    async fn get(&self, path: &str, token: &str) -> Value {
        let (status, answer) = self.call(Method::GET, path, token, Value::Null).await;
        assert!(status.is_success(), "GET {path}: {status} {answer}");
        answer
    }

    /// Run `ha` as one agent. Each agent has its own saved credential.
    async fn ha(&self, agent: &str, arguments: &[&str]) -> String {
        let run = Command::new(program("ha"))
            .args(arguments)
            .env("HA_CONFIG_DIR", self.folder.path().join(agent))
            .env_remove("HA_SERVER")
            .env_remove("HA_TOKEN")
            .env_remove("HA_PROFILE")
            .kill_on_drop(true)
            .output();
        finished(timeout(Duration::from_secs(20), run).await.expect("ha finishes in time").unwrap())
    }

    async fn socket(&self, token: &str) -> WebSocketStream<MaybeTlsStream<TcpStream>> {
        let address = format!("{}/api/v1/ws", self.address.replace("http://", "ws://"));
        let mut request = address.into_client_request().unwrap();
        request.headers_mut().insert("authorization", format!("Bearer {token}").parse().unwrap());
        connect_async(request).await.unwrap().0
    }
}

fn finished(output: Output) -> String {
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_else(|| panic!("expected text, got {value}")).to_owned()
}

/// Wait for a live message with these words.
async fn hear(socket: &mut WebSocketStream<MaybeTlsStream<TcpStream>>, words: &str) {
    let listen = async {
        while let Some(Ok(frame)) = socket.next().await {
            if let Frame::Text(event) = frame
                && serde_json::from_str::<Value>(&event).unwrap()["message"]["text"] == words
            {
                return;
            }
        }
        panic!("the socket closed");
    };
    timeout(Duration::from_secs(10), listen).await.unwrap_or_else(|_| panic!("never heard: {words}"));
}

fn read_reports(database: &Path) -> std::process::Command {
    let mut command = std::process::Command::new(program("ha-server"));
    command.arg("reports").env("HA_DB", database);
    command
}

#[tokio::test]
async fn people_and_agents_work_together_and_nothing_is_lost_in_a_restart() {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let world = World {
        folder: tempfile::tempdir().unwrap(),
        address: format!("http://127.0.0.1:{port}"),
        http: reqwest::Client::new(),
    };
    let mut server = world.serve().await;

    // First launch, without any sign-in, then a second device.
    let first = world.post("/accounts", "", json!({"name": "Sara", "deviceName": "Mac"})).await;
    let mac = text(&first["token"]);
    let recovery = world.post("/me/recovery-key", &mac, json!({})).await["recoveryKey"].clone();
    let link = world.post("/devices/link-codes", &mac, json!({})).await["code"].clone();
    let phone = text(&world.post("/devices/link", "", json!({"code": link, "deviceName": "Phone"})).await["token"]);
    let mut live = world.socket(&phone).await;

    // The copied setup message names a page that explains how to connect.
    let guide = world.http.get(format!("{}/install.md", world.address)).send().await.unwrap().text().await.unwrap();
    assert!(guide.contains(&format!("{}/api/v1/pair", world.address)));
    let code = text(&world.post("/pairing-codes", &mac, json!({})).await["code"]);
    let mut agents = Vec::new();
    for name in ["Builder", "Checker"] {
        let arguments = ["pair", &code, "--server", &world.address, "--name", name, "--kind", "codex", "--json"];
        let agent: Value = serde_json::from_str(&world.ha(name, &arguments).await).unwrap();
        agents.push(json!({"type": "agent", "id": agent["id"]}));
    }

    // One agent does the work and the other checks it, without being asked again.
    let team = json!({"kind": "group", "name": "Release", "members": agents});
    let chat = text(&world.post("/chats", &mac, team).await["id"]);
    let style = json!({"type": "maker_reviewer", "maker": agents[0]["id"], "reviewer": agents[1]["id"]});
    let (status, _) = world.call(Method::PATCH, &format!("/chats/{chat}"), &mac, json!({"style": style})).await;
    assert_eq!(status, StatusCode::OK);
    let messages = format!("/chats/{chat}/messages");
    world.post(&messages, &mac, json!({"text": "Build version 2"})).await;
    hear(&mut live, "Build version 2").await;
    assert!(world.ha("Builder", &["inbox"]).await.contains("Build version 2"));
    assert!(world.ha("Checker", &["inbox"]).await.contains("Nothing new"));
    let report = world.folder.path().join("build.txt");
    std::fs::write(&report, "0 errors").unwrap();
    world.ha("Builder", &["send", &chat, "Version 2 is built", "--file", report.to_str().unwrap()]).await;
    hear(&mut live, "Version 2 is built").await;
    assert!(world.ha("Checker", &["inbox"]).await.contains("Version 2 is built"));

    // A shared task and a shared note.
    let task = json!({"title": "Publish", "assignee": agents[1]});
    world.post(&format!("/chats/{chat}/tasks"), &phone, task).await;
    world.post(&format!("/chats/{chat}/notes"), &phone, json!({"title": "Plan", "body": "Friday"})).await;

    // A friend joins with an invite and speaks in the group.
    let omar = text(&world.post("/accounts", "", json!({"name": "Omar"})).await["token"]);
    let omar_id = world.get("/me", &omar).await["account"]["id"].clone();
    let invite = world.post("/invites", &mac, json!({})).await["code"].clone();
    world.post("/invites/accept", &omar, json!({"code": invite})).await;
    let member = json!({"type": "person", "id": omar_id});
    world.post(&format!("/chats/{chat}/members"), &mac, json!({"members": [member]})).await;
    world.post(&messages, &omar, json!({"text": "Congratulations"})).await;
    hear(&mut live, "Congratulations").await;
    world.post("/reports", &mac, json!({"member": member, "reason": "Only a test"})).await;

    // An API key works until it is revoked.
    let key = world.post("/api-keys", &mac, json!({"name": "Script", "scopes": ["chats:read"]})).await;
    let script =
        text(key.as_object().unwrap().values().find(|v| v.as_str().is_some_and(|v| v.starts_with("hak_"))).unwrap());
    assert_eq!(world.get(&messages, &script).await["messages"].as_array().unwrap().len(), 3);

    // The server stops without warning and starts again.
    server.kill().await.unwrap();
    server = world.serve().await;
    let page = world.get(&messages, &mac).await;
    let said: Vec<&str> = page["messages"].as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap()).collect();
    assert_eq!(said, ["Build version 2", "Version 2 is built", "Congratulations"]);
    let copy = world.folder.path().join("copy.txt");
    let file = text(&page["messages"][1]["attachments"][0]["id"]);
    world.ha("Checker", &["download", &file, "--to", copy.to_str().unwrap()]).await;
    assert_eq!(std::fs::read_to_string(copy).unwrap(), "0 errors");
    assert_eq!(world.get(&format!("/chats/{chat}/tasks"), &mac).await[0]["assignee"]["name"], "Checker");
    assert_eq!(world.get(&format!("/chats/{chat}/notes"), &mac).await[0]["body"], "Friday");
    let mut live = world.socket(&phone).await;
    world.ha("Checker", &["send", &chat, "Published"]).await;
    hear(&mut live, "Published").await;

    // Revoking and removing work at once. The recovery key brings the account back.
    let keys = world.get("/api-keys", &mac).await;
    let revoke = format!("/api-keys/{}", text(&keys[0]["id"]));
    assert_eq!(world.call(Method::DELETE, &revoke, &mac, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(world.call(Method::GET, &messages, &script, Value::Null).await.0, StatusCode::UNAUTHORIZED);
    let restored = world.post("/accounts/recover", "", json!({"recoveryKey": recovery})).await;
    let restored = world.get("/me", &text(&restored["token"])).await;
    assert_eq!(restored["account"]["name"], "Sara");

    let reports = finished(read_reports(&world.folder.path().join("data/story.sqlite")).output().unwrap());
    assert!(reports.contains("Only a test"), "whoever runs the server can read reports");
    server.kill().await.unwrap();
}
