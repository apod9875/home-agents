//! Attachments, shared files and webhooks. Webhooks call a real local receiver.

mod common;

use std::time::Duration;

use axum::{Router, body::Bytes, http::HeaderMap, routing::post};
use common::{Server, code, text};
use hmac::{Hmac, KeyInit, Mac};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sha2::Sha256;
use tokio::{sync::mpsc, time::timeout};

impl Server {
    async fn upload(&self, token: &str, name: &str, mime: &str, bytes: &[u8]) -> (StatusCode, Value) {
        let request = self.http.post(format!("{}/uploads", self.base)).query(&[("name", name)]);
        let request = request.bearer_auth(token).header("content-type", mime).body(bytes.to_vec());
        let response = request.send().await.unwrap();
        (response.status(), response.json().await.unwrap())
    }

    async fn download(&self, token: &str, id: &str) -> reqwest::Response {
        self.http.get(format!("{}/uploads/{id}", self.base)).bearer_auth(token).send().await.unwrap()
    }

    /// An owner, one agent (id and token) and their direct chat.
    async fn pair_up(&self) -> (String, String, String, String) {
        let owner = self.launch().await;
        let (id, token) = self.agent(&owner, "Helper").await;
        let body = json!({"kind": "direct", "members": [{"type": "agent", "id": id}]});
        let chat = text(&self.post("/chats", &owner, body).await.1["id"]);
        (owner, id, token, chat)
    }

    fn stored_files(&self) -> usize {
        std::fs::read_dir(self.folder.path().join("files")).unwrap().count()
    }
}

#[tokio::test]
async fn msg_10_attachments_reach_members_only() {
    let server = Server::start().await;
    let (owner, _, agent_token, chat) = server.pair_up().await;
    let (status, file) = server.upload(&owner, "../تقرير.html", "text/html", b"<script>alert(1)</script>").await;
    assert_eq!((status, &file["name"], &file["size"]), (StatusCode::CREATED, &json!("تقرير.html"), &json!(25)));
    let id = text(&file["id"]);
    assert_eq!(server.download(&agent_token, &id).await.status(), StatusCode::NOT_FOUND, "not shared yet");

    let path = format!("/chats/{chat}/messages");
    let message = json!({"attachments": [id]});
    assert_eq!(server.post(&path, &agent_token, message.clone()).await.0, StatusCode::NOT_FOUND, "not its upload");
    let (status, sent) = server.post(&path, &owner, message.clone()).await;
    assert_eq!((status, &sent["message"]["attachments"][0]), (StatusCode::CREATED, &file));
    assert_eq!(server.post(&path, &owner, message).await.0, StatusCode::NOT_FOUND, "shared once");
    let (_, inbox) = server.get("/inbox", &agent_token).await;
    assert_eq!(inbox["items"][0]["message"]["attachments"][0]["name"], "تقرير.html");

    let response = server.download(&agent_token, &id).await;
    assert_eq!(response.status(), StatusCode::OK);
    let header = |name: &str| response.headers()[name].to_str().unwrap().to_owned();
    assert!(header("content-disposition").starts_with("attachment;"), "never opened as a page");
    assert_eq!(header("x-content-type-options"), "nosniff");
    assert!(header("content-security-policy").contains("sandbox"));
    assert_eq!(response.bytes().await.unwrap().as_ref(), b"<script>alert(1)</script>");
    assert_eq!(server.download(&server.launch().await, &id).await.status(), StatusCode::NOT_FOUND, "a stranger");

    let recall = format!("/messages/{}", text(&sent["message"]["id"]));
    assert_eq!(server.delete(&recall, &owner).await.0, StatusCode::NO_CONTENT);
    assert_eq!(server.download(&owner, &id).await.status(), StatusCode::NOT_FOUND);
    assert_eq!(server.stored_files(), 0, "a recalled file is really deleted");
}

#[tokio::test]
async fn msg_10_limits_and_hidden_image_data() {
    let server = Server::with(|config| {
        config.upload_max = 1000;
        config.storage_max = 1500;
    })
    .await;
    let (owner, _, _, chat) = server.pair_up().await;
    let (status, body) = server.upload(&owner, "big", "text/plain", &[b'x'; 1001]).await;
    assert_eq!((status, code(&body)), (StatusCode::PAYLOAD_TOO_LARGE, "too_large"));
    let (status, body) = server.upload(&owner, "photo.heic", "image/heic", b"\0\0\0\x18ftypheic\0\0\0\0").await;
    assert_eq!((status, code(&body)), (StatusCode::UNSUPPORTED_MEDIA_TYPE, "image_format"));

    let photo = b"\xFF\xD8\xFF\xFE\x00\x0Bsecret GP\xFF\xDA\x00\x04ab picture \xFF\xD9";
    let (status, file) = server.upload(&owner, "photo.jpg", "text/plain", photo).await;
    assert_eq!((status, &file["mime"]), (StatusCode::CREATED, &json!("image/jpeg")), "known by its content");
    let stored = server.download(&owner, &text(&file["id"])).await.bytes().await.unwrap();
    assert_eq!(stored.as_ref(), b"\xFF\xD8\xFF\xDA\x00\x04ab picture \xFF\xD9");

    assert_eq!(server.upload(&owner, "a", "text/plain", &[b'x'; 900]).await.0, StatusCode::CREATED);
    let (status, body) = server.upload(&owner, "b", "text/plain", &[b'x'; 900]).await;
    assert_eq!((status, code(&body)), (StatusCode::INSUFFICIENT_STORAGE, "storage_full"));
    let many: Vec<String> = (0..11).map(|i| i.to_string()).collect();
    let message = json!({"text": "x", "attachments": many});
    let (status, _) = server.post(&format!("/chats/{chat}/messages"), &owner, message).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn grp_1_files_are_listed_and_deleted_by_their_sender() {
    let server = Server::with(|config| config.housekeeping = Duration::from_millis(50)).await;
    let (owner, _, agent_token, chat) = server.pair_up().await;
    let path = format!("/chats/{chat}/files");
    let (_, file) = server.upload(&owner, "plan.txt", "text/plain", b"plan").await;
    let id = text(&file["id"]);
    assert_eq!(server.post(&path, &owner, json!({"uploadId": id})).await.0, StatusCode::NO_CONTENT);
    let (_, files) = server.get(&path, &agent_token).await;
    assert_eq!((&files[0]["name"], &files[0]["sender"]["name"]), (&json!("plan.txt"), &json!("Me")));
    assert_eq!(server.delete(&format!("{path}/{id}"), &agent_token).await.0, StatusCode::FORBIDDEN);
    assert_eq!(server.delete(&format!("{path}/{id}"), &owner).await.0, StatusCode::NO_CONTENT);
    assert_eq!(server.get(&path, &owner).await.1, json!([]));

    server.upload(&owner, "forgotten", "text/plain", b"x").await;
    assert_eq!(server.stored_files(), 1);
    sqlx::query("UPDATE uploads SET created_at = 1").execute(&mut server.database().await).await.unwrap();
    for _ in 0..60 {
        if server.stored_files() == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("an upload that was never shared is deleted after a day");
}

type Call = (HeaderMap, String);

/// A webhook receiver that answers with the given statuses in turn, then 200.
async fn receiver(mut answers: Vec<StatusCode>) -> (String, mpsc::UnboundedReceiver<Call>) {
    let (send, receive) = mpsc::unbounded_channel();
    answers.reverse();
    let answers = std::sync::Arc::new(std::sync::Mutex::new(answers));
    let app = Router::new().route(
        "/hook",
        post(move |headers: HeaderMap, body: Bytes| async move {
            send.send((headers, String::from_utf8(body.to_vec()).unwrap())).unwrap();
            answers.lock().unwrap().pop().unwrap_or(StatusCode::OK)
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/hook", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, receive)
}

async fn next(calls: &mut mpsc::UnboundedReceiver<Call>) -> Call {
    timeout(Duration::from_secs(5), calls.recv()).await.expect("a call within 5 seconds").unwrap()
}

async fn quiet(calls: &mut mpsc::UnboundedReceiver<Call>) -> bool {
    timeout(Duration::from_millis(300), calls.recv()).await.is_err()
}

async fn webhook_server() -> Server {
    Server::with(|config| {
        config.allow_private_webhooks = true;
        config.webhook_retry = Duration::from_millis(20);
        config.housekeeping = Duration::from_millis(50);
    })
    .await
}

#[tokio::test]
async fn wak_1_4_a_message_calls_the_signed_webhook_up_to_the_daily_limit() {
    let server = webhook_server().await;
    let (owner, id, _, chat) = server.pair_up().await;
    let (url, mut calls) = receiver(vec![StatusCode::BAD_GATEWAY]).await;
    let wake = format!("/agents/{id}/wake");
    let (status, saved) = server.call(Method::PUT, &wake, &owner, Some(json!({"url": url, "dailyCap": 2}))).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let secret = text(&saved["secret"]);

    let path = format!("/chats/{chat}/messages");
    let (_, sent) = server.post(&path, &owner, json!({"text": "private words"})).await;
    let (first, _) = next(&mut calls).await;
    let (headers, body) = next(&mut calls).await;
    assert!(first.contains_key("ha-signature"), "the failed call is tried again");
    let timestamp = headers["ha-timestamp"].to_str().unwrap();
    let signature = headers["ha-signature"].to_str().unwrap().strip_prefix("v1=").unwrap();
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(format!("{timestamp}.{body}").as_bytes());
    let expected: String = mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(signature, expected);
    let call: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(call["messageId"], sent["message"]["id"]);
    assert_eq!(
        (&call["type"], &call["reason"], &call["fromOwner"]),
        (&json!("message"), &json!("direct"), &json!(true))
    );
    assert!(!body.contains("private words"));

    server.post(&path, &owner, json!({"text": "two"})).await;
    next(&mut calls).await;
    server.post(&path, &owner, json!({"text": "three"})).await;
    assert!(quiet(&mut calls).await, "the daily limit holds");
    let (_, now) = server.get(&wake, &owner).await;
    assert_eq!((&now["usedToday"], &now["dailyCap"]), (&json!(2), &json!(2)));
    assert!(!now.to_string().contains(&secret), "the secret is shown once");

    let (_, tested) = server.post(&format!("{wake}/test"), &owner, json!({})).await;
    assert_eq!(tested["ok"], true, "{tested}");
    let (_, body) = next(&mut calls).await;
    assert!(body.contains(r#""type":"test""#));
    assert_eq!(server.delete(&wake, &owner).await.0, StatusCode::NO_CONTENT);
    assert_eq!(server.get(&wake, &owner).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn wak_3_other_people_wake_an_agent_only_when_its_owner_allows_it() {
    let server = webhook_server().await;
    let (owner, id, _, _) = server.pair_up().await;
    let friend = server.launch().await;
    let (_, invite) = server.post("/invites", &owner, json!({})).await;
    let (_, me) = server.get("/me", &friend).await;
    server.post("/invites/accept", &friend, json!({"code": invite["code"]})).await;
    let members = json!([{"type": "agent", "id": id}, {"type": "person", "id": me["account"]["id"]}]);
    let (_, chat) = server.post("/chats", &owner, json!({"kind": "group", "name": "T", "members": members})).await;
    let path = format!("/chats/{}/messages", text(&chat["id"]));

    let (url, mut calls) = receiver(vec![]).await;
    let wake = format!("/agents/{id}/wake");
    server.call(Method::PUT, &wake, &owner, Some(json!({"url": url}))).await;
    let (_, sent) = server.post(&path, &friend, json!({"text": "@Helper hi"})).await;
    assert_eq!(sent["notified"], json!([id]), "it still reaches the inbox");
    assert!(quiet(&mut calls).await);
    let (_, saved) = server.call(Method::PUT, &wake, &owner, Some(json!({"url": url, "allowOthers": true}))).await;
    assert_eq!(saved["secret"], Value::Null, "the secret stays the same");
    server.post(&path, &friend, json!({"text": "@Helper hi"})).await;
    assert!(next(&mut calls).await.1.contains(r#""fromOwner":false"#));
    assert_eq!(server.get(&wake, &friend).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn wak_5_check_ins_come_when_due() {
    let server = webhook_server().await;
    let (owner, id, _, _) = server.pair_up().await;
    let (url, mut calls) = receiver(vec![]).await;
    let wake = format!("/agents/{id}/wake");
    let set = |minutes: i64| Some(json!({"url": url, "checkinMinutes": minutes}));
    assert_eq!(server.call(Method::PUT, &wake, &owner, set(1)).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(server.call(Method::PUT, &wake, &owner, set(60)).await.0, StatusCode::OK);
    assert!(quiet(&mut calls).await, "not due yet");
    sqlx::query("UPDATE wakes SET checked_in_at = checked_in_at - 3600000")
        .execute(&mut server.database().await)
        .await
        .unwrap();
    assert!(next(&mut calls).await.1.contains(r#""type":"check_in""#));
    assert!(quiet(&mut calls).await, "once per interval");
}

#[tokio::test]
async fn webhooks_cannot_reach_the_servers_own_network_by_default() {
    let server = Server::start().await;
    let (owner, id, _, _) = server.pair_up().await;
    let (_, mut calls) = receiver(vec![]).await;
    let wake = format!("/agents/{id}/wake");
    for url in ["http://example.com/", "https://127.0.0.1/hook", "https://169.254.169.254/latest", "https://[::1]/"] {
        let (status, _) = server.call(Method::PUT, &wake, &owner, Some(json!({"url": url}))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{url}");
    }
    // A name is only known to be private once it is looked up.
    let (status, _) = server.call(Method::PUT, &wake, &owner, Some(json!({"url": "https://localhost/hook"}))).await;
    assert_eq!(status, StatusCode::OK);
    let (_, tested) = server.post(&format!("{wake}/test"), &owner, json!({})).await;
    assert_eq!((&tested["ok"], &tested["detail"]), (&json!(false), &json!("The webhook couldn't be reached.")));
    assert!(quiet(&mut calls).await);
}
