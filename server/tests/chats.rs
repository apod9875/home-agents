//! Chats, messages, live delivery and work styles over real HTTP and WebSocket.

mod common;

use std::time::{Duration, Instant};

use common::{Server, code, text};
use futures_util::StreamExt;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message as Frame, client::IntoClientRequest},
};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

fn agent(id: &str) -> Value {
    json!({"type": "agent", "id": id})
}

impl Server {
    async fn chat(&self, token: &str, body: Value) -> String {
        let (status, chat) = self.post("/chats", token, body).await;
        assert_eq!(status, StatusCode::CREATED, "{chat}");
        text(&chat["id"])
    }

    async fn group(&self, token: &str, agents: &[&str]) -> String {
        let members: Vec<Value> = agents.iter().map(|id| agent(id)).collect();
        self.chat(token, json!({"kind": "group", "name": "Team", "members": members})).await
    }

    /// Send a message and return the whole answer.
    async fn say(&self, token: &str, chat: &str, words: &str) -> Value {
        let (status, sent) = self.post(&format!("/chats/{chat}/messages"), token, json!({"text": words})).await;
        assert_eq!(status, StatusCode::CREATED, "{sent}");
        sent
    }

    async fn inbox(&self, token: &str, query: &str) -> Value {
        let (status, inbox) = self.get(&format!("/inbox{query}"), token).await;
        assert_eq!(status, StatusCode::OK, "{inbox}");
        inbox
    }

    async fn socket(&self, token: &str) -> Socket {
        let mut request = format!("{}/ws", self.base.replace("http://", "ws://")).into_client_request().unwrap();
        request.headers_mut().insert("authorization", format!("Bearer {token}").parse().unwrap());
        let (mut socket, _) = connect_async(request).await.unwrap();
        assert_eq!(next_event(&mut socket).await.unwrap()["type"], "ready");
        socket
    }
}

/// The next event, or `None` once the server closes the socket.
async fn next_event(socket: &mut Socket) -> Option<Value> {
    loop {
        match timeout(Duration::from_secs(5), socket.next()).await.expect("an event within 5 seconds") {
            Some(Ok(Frame::Text(words))) => return Some(serde_json::from_str(&words).unwrap()),
            Some(Ok(Frame::Ping(_) | Frame::Pong(_))) => {}
            _ => return None,
        }
    }
}

#[tokio::test]
async fn msg_1_7_8_direct_chat_is_live_in_both_directions() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let (id, token) = server.agent(&owner, "Builder").await;
    let request = json!({"kind": "direct", "members": [agent(&id)]});
    let chat = server.chat(&owner, request.clone()).await;
    let (status, again) = server.post("/chats", &owner, request).await;
    assert_eq!((status, text(&again["id"])), (StatusCode::OK, chat.clone()), "one chat per pair");

    let mut app = server.socket(&owner).await;
    let started = Instant::now();
    let (inbox, _) = tokio::join!(server.inbox(&token, "?wait=20"), async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        server.say(&owner, &chat, "Hello **there**").await
    });
    assert!(started.elapsed() < Duration::from_secs(5), "the waiting inbox answers at once");
    assert_eq!(inbox["items"][0]["reason"], "direct");
    assert_eq!(inbox["items"][0]["fromOwner"], true);
    assert_eq!(inbox["items"][0]["message"]["text"], "Hello **there**");
    assert_eq!(next_event(&mut app).await.unwrap()["message"]["text"], "Hello **there**");

    server.say(&token, &chat, "Hi!").await;
    assert_eq!(next_event(&mut app).await.unwrap()["type"], "work", "the agent has the request");
    let event = next_event(&mut app).await.unwrap();
    assert_eq!(event["type"], "message");
    assert_eq!(event["message"]["sender"]["name"], "Builder");
}

#[tokio::test]
async fn msg_7_catch_up_and_paging() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let (id, token) = server.agent(&owner, "A").await;
    let chat = server.group(&owner, &[&id]).await;
    let mut seqs = Vec::new();
    for i in 0..5 {
        seqs.push(server.say(&token, &chat, &format!("m{i}")).await["message"]["seq"].as_i64().unwrap());
    }
    let words =
        |page: &Value| page["messages"].as_array().unwrap().iter().map(|m| text(&m["text"])).collect::<Vec<_>>();
    let path = format!("/chats/{chat}/messages");
    let (_, newest) = server.get(&format!("{path}?limit=2"), &owner).await;
    assert_eq!((words(&newest), &newest["hasMore"]), (vec!["m3".into(), "m4".into()], &json!(true)));
    let (_, older) = server.get(&format!("{path}?limit=5&before={}", seqs[3]), &owner).await;
    assert_eq!((words(&older), &older["hasMore"]), (vec!["m0".into(), "m1".into(), "m2".into()], &json!(false)));
    let (_, missed) = server.get(&format!("{path}?after={}", seqs[2]), &owner).await;
    assert_eq!(words(&missed), ["m3", "m4"]);
    assert_eq!(server.get(&format!("{path}?limit=x"), &owner).await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn msg_2_3_4_groups_mentions_replies_and_length() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let (a, a_token) = server.agent(&owner, "Ann").await;
    let (b, _) = server.agent(&owner, "Bob").await;
    let chat = server.group(&owner, &[&a, &b]).await;

    assert_eq!(server.say(&owner, &chat, "hello all").await["notified"], json!([]));
    let sent = server.say(&owner, &chat, "@bob please look").await;
    assert_eq!(sent["notified"], json!([b]));
    assert_eq!(sent["message"]["mentions"], json!([agent(&b)]));

    let from_ann = server.say(&a_token, &chat, "Done").await;
    let reply = json!({"text": "Thanks", "replyTo": from_ann["message"]["id"]});
    let path = format!("/chats/{chat}/messages");
    assert_eq!(server.post(&path, &owner, reply).await.1["notified"], json!([a]));

    for bad in ["   ".to_owned(), "x".repeat(10_001)] {
        assert_eq!(server.post(&path, &owner, json!({"text": bad})).await.0, StatusCode::BAD_REQUEST);
    }
    let outsider = json!({"text": "hi", "mentions": [agent("nobody")]});
    assert_eq!(server.post(&path, &owner, outsider).await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_retried_send_is_stored_once() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let (id, token) = server.agent(&owner, "A").await;
    let chat = server.chat(&owner, json!({"kind": "direct", "members": [agent(&id)]})).await;
    let path = format!("/chats/{chat}/messages");
    let body = json!({"text": "once", "clientId": "c1"});
    let (first_status, first) = server.post(&path, &owner, body.clone()).await;
    let (second_status, second) = server.post(&path, &owner, body).await;
    assert_eq!((first_status, second_status), (StatusCode::CREATED, StatusCode::OK));
    assert_eq!(first, second);
    assert_eq!(server.inbox(&token, "").await["items"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn msg_5_recall_within_two_minutes() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let (id, token) = server.agent(&owner, "A").await;
    let chat = server.chat(&owner, json!({"kind": "direct", "members": [agent(&id)]})).await;
    let mut app = server.socket(&owner).await;
    let message = text(&server.say(&owner, &chat, "oops").await["message"]["id"]);
    let path = format!("/messages/{message}");
    assert_eq!(server.delete(&path, &token).await.0, StatusCode::FORBIDDEN, "someone else's message");
    assert_eq!(server.delete(&path, &server.launch().await).await.0, StatusCode::NOT_FOUND, "a stranger");
    assert_eq!(server.delete(&path, &owner).await.0, StatusCode::NO_CONTENT);
    assert_eq!(next_event(&mut app).await.unwrap()["type"], "message");
    assert_eq!(next_event(&mut app).await.unwrap(), json!({"type": "recalled", "chatId": chat, "messageId": message}));
    let (_, page) = server.get(&format!("/chats/{chat}/messages"), &owner).await;
    assert_eq!((&page["messages"][0]["recalled"], &page["messages"][0]["text"]), (&json!(true), &json!("")));
    assert_eq!(server.inbox(&token, "").await["items"], json!([]), "unread copies are withdrawn");

    let late = text(&server.say(&owner, &chat, "keep").await["message"]["id"]);
    sqlx::query("UPDATE messages SET created_at = created_at - 121000")
        .execute(&mut server.database().await)
        .await
        .unwrap();
    let (status, body) = server.delete(&format!("/messages/{late}"), &owner).await;
    assert_eq!((status, code(&body)), (StatusCode::CONFLICT, "too_late"));
}

#[tokio::test]
async fn msg_6_unread_counts_and_read_positions() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let (id, token) = server.agent(&owner, "A").await;
    let chat = server.chat(&owner, json!({"kind": "direct", "members": [agent(&id)]})).await;
    server.say(&token, &chat, "one").await;
    let seq = server.say(&token, &chat, "two").await["message"]["seq"].as_i64().unwrap();
    let (_, chats) = server.get("/chats", &owner).await;
    assert_eq!((&chats[0]["unread"], &chats[0]["lastMessage"]["text"]), (&json!(2), &json!("two")));

    let mut other_device = server.socket(&owner).await;
    let path = format!("/chats/{chat}/read");
    let (_, read) = server.call(Method::PUT, &path, &owner, Some(json!({"seq": seq + 999}))).await;
    assert_eq!(read["seq"], seq, "never past the last message");
    assert_eq!(next_event(&mut other_device).await.unwrap()["type"], "read");
    let (_, read) = server.call(Method::PUT, &path, &owner, Some(json!({"seq": 1}))).await;
    assert_eq!(read["seq"], seq, "never backwards");
    assert_eq!(server.get(&format!("/chats/{chat}"), &owner).await.1["unread"], 0);
}

#[tokio::test]
async fn msg_8_inbox_repeats_until_confirmed() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let (id, token) = server.agent(&owner, "A").await;
    let chat = server.chat(&owner, json!({"kind": "direct", "members": [agent(&id)]})).await;
    server.say(&owner, &chat, "first").await;
    let inbox = server.inbox(&token, "").await;
    assert_eq!(server.inbox(&token, "").await, inbox, "unconfirmed items come again");
    let confirmed = server.inbox(&token, &format!("?since={}", inbox["cursor"])).await;
    assert_eq!(confirmed["items"], json!([]));
    server.inbox(&token, "?since=999999").await;
    server.say(&owner, &chat, "second").await;
    let next = server.inbox(&token, "").await;
    assert_eq!(next["items"].as_array().unwrap().len(), 1, "a wrong cursor hides nothing new");
    assert_eq!(next["items"][0]["message"]["text"], "second");
    assert_eq!(server.get("/inbox", &owner).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn msg_11_work_moves_from_waiting_to_working_to_done() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let mut socket = server.socket(&owner).await;
    let (maker, maker_token) = server.agent(&owner, "Maker").await;
    assert_eq!(next_event(&mut socket).await.unwrap()["type"], "agents", "a new agent appears live");
    let (reviewer, reviewer_token) = server.agent(&owner, "Reviewer").await;
    assert_eq!(next_event(&mut socket).await.unwrap()["type"], "agents");
    let chat = server.group(&owner, &[&maker, &reviewer]).await;
    let style = json!({"style": {"type": "maker_reviewer", "maker": maker, "reviewer": reviewer}});
    server.call(Method::PATCH, &format!("/chats/{chat}"), &owner, Some(style)).await;
    let path = format!("/chats/{chat}/work");
    let work = async || {
        let (status, tickets) = server.get(&path, &owner).await;
        assert_eq!(status, StatusCode::OK, "{tickets}");
        let open = server.get(&format!("/chats/{chat}"), &owner).await.1["openRequests"].as_i64().unwrap();
        let list = tickets.as_array().unwrap();
        let line: Vec<String> =
            list.iter().map(|t| format!("{} {}", text(&t["agent"]["name"]), text(&t["status"]))).collect();
        (line.join(", "), open)
    };
    assert_eq!(work().await, (String::new(), 0));

    server.say(&owner, &chat, "Build it").await;
    assert_eq!(work().await, ("Maker waiting".into(), 1));
    while next_event(&mut socket).await.unwrap()["type"] != "message" {}
    server.inbox(&maker_token, "").await;
    assert_eq!(next_event(&mut socket).await.unwrap(), json!({"type": "work", "chatId": chat}));
    assert_eq!(work().await, ("Maker working".into(), 1));

    server.say(&maker_token, &chat, "Built").await;
    assert_eq!(work().await, ("Maker done, Reviewer waiting".into(), 1));
    server.inbox(&reviewer_token, "").await;
    server.say(&reviewer_token, &chat, "Looks right").await;
    assert_eq!(work().await, ("Maker done, Reviewer done".into(), 0));

    // The next request starts a new round, and a stranger can't see any of it.
    server.say(&owner, &chat, "Build the next one").await;
    assert_eq!(work().await, ("Maker waiting".into(), 1));
    let stranger = server.launch().await;
    assert_eq!(server.get(&path, &stranger).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn msg_9_agent_to_agent_chat_is_seen_only_by_the_owner() {
    let server = Server::start().await;
    let (owner, stranger) = (server.launch().await, server.launch().await);
    let (a, a_token) = server.agent(&owner, "A").await;
    let (b, b_token) = server.agent(&owner, "B").await;
    let (_, c_token) = server.agent(&owner, "C").await;
    let (foreign, _) = server.agent(&stranger, "F").await;
    let mut owner_app = server.socket(&owner).await;
    let mut stranger_app = server.socket(&stranger).await;

    let chat = server.chat(&a_token, json!({"kind": "direct", "members": [agent(&b)]})).await;
    let sent = server.say(&a_token, &chat, "psst").await;
    assert_eq!(sent["notified"], json!([b]));
    assert_eq!(next_event(&mut owner_app).await.unwrap()["type"], "chat");
    assert_eq!(next_event(&mut owner_app).await.unwrap()["message"]["text"], "psst");
    assert_eq!(server.get("/chats", &owner).await.1[0]["id"], json!(chat));
    server.say(&owner, &chat, "I'm watching").await;
    assert_eq!(server.inbox(&b_token, "").await["items"].as_array().unwrap().len(), 2);

    for token in [&stranger, &c_token] {
        assert_eq!(server.get(&format!("/chats/{chat}/messages"), token).await.0, StatusCode::NOT_FOUND);
        assert_eq!(server.get("/chats", token).await.1, json!([]));
    }
    assert!(
        timeout(Duration::from_millis(300), stranger_app.next())
            .await
            .map_or(true, |f| { matches!(f, Some(Ok(Frame::Ping(_)))) })
    );
    let request = json!({"kind": "direct", "members": [agent(&foreign)]});
    assert_eq!(server.post("/chats", &a_token, request).await.0, StatusCode::NOT_FOUND);
    let request = json!({"kind": "group", "name": "x", "members": [agent(&a)]});
    assert_eq!(server.post("/chats", &stranger, request).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn acc_4_agt_6_removing_a_credential_ends_live_connections() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let (_, link) = server.post("/devices/link-codes", &owner, json!({})).await;
    let (_, session) = server.post("/devices/link", "", json!({"code": link["code"]})).await;
    let mut phone = server.socket(&text(&session["token"])).await;
    server.delete(&format!("/devices/{}", text(&session["device"]["id"])), &owner).await;
    assert!(next_event(&mut phone).await.is_none(), "the removed device's socket closes");

    let (id, token) = server.agent(&owner, "A").await;
    let ((status, _), _) = tokio::join!(server.get("/inbox?wait=20", &token), async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        server.delete(&format!("/agents/{id}/token"), &owner).await
    });
    assert_eq!(status, StatusCode::UNAUTHORIZED, "the waiting inbox ends");
}

#[tokio::test]
async fn sty_4_7_relay_runs_in_order_and_agents_pause_without_a_person() {
    let server = Server::with(|config| config.max_agent_turns = 2).await;
    let owner = server.launch().await;
    let (a, a_token) = server.agent(&owner, "A").await;
    let (b, b_token) = server.agent(&owner, "B").await;
    let (c, _) = server.agent(&owner, "C").await;
    let chat = server.group(&owner, &[&a, &b]).await;
    let path = format!("/chats/{chat}");
    let style = |order: Value| Some(json!({"style": {"type": "relay", "order": order}}));
    for bad in [json!([]), json!([a, a]), json!([a, c])] {
        assert_eq!(server.call(Method::PATCH, &path, &owner, style(bad)).await.0, StatusCode::BAD_REQUEST);
    }
    assert_eq!(server.call(Method::PATCH, &path, &a_token, style(json!([a]))).await.0, StatusCode::FORBIDDEN);
    assert_eq!(server.call(Method::PATCH, &path, &owner, style(json!([b, a]))).await.0, StatusCode::OK);

    assert_eq!(server.say(&owner, &chat, "Go").await["notified"], json!([b]));
    let sent = server.say(&b_token, &chat, "Part one").await;
    assert_eq!((&sent["notified"], &sent["paused"]), (&json!([a]), &json!(false)));
    let sent = server.say(&a_token, &chat, "@B again?").await;
    assert_eq!((&sent["notified"], &sent["paused"]), (&json!([]), &json!(true)));
    assert_eq!(server.say(&owner, &chat, "Carry on").await["notified"], json!([b]));
}

#[tokio::test]
async fn agents_leave_groups_and_their_work_style_follows() {
    let server = Server::start().await;
    let owner = server.launch().await;
    let (a, a_token) = server.agent(&owner, "A").await;
    let (b, _) = server.agent(&owner, "B").await;
    let chat = server.group(&owner, &[&a]).await;
    let path = format!("/chats/{chat}");
    let (_, group) = server.post(&format!("{path}/members"), &owner, json!({"members": [agent(&b)]})).await;
    assert_eq!(group["members"].as_array().unwrap().len(), 3);
    let style = json!({"style": {"type": "coordinator", "lead": a}});
    server.call(Method::PATCH, &path, &owner, Some(style.clone())).await;
    server.say(&owner, &chat, "work").await;
    let task = json!({"title": "Build it", "assignee": agent(&a)});
    assert_eq!(server.post(&format!("{path}/tasks"), &owner, task).await.0, StatusCode::CREATED);
    assert_eq!(server.delete(&format!("{path}/members/agent/{a}"), &owner).await.0, StatusCode::NO_CONTENT);
    let (_, group) = server.get(&path, &owner).await;
    assert_eq!(server.get(&format!("{path}/tasks"), &owner).await.1[0]["assignee"], Value::Null);
    assert_eq!(group["style"]["type"], "on_call");
    assert_eq!(server.inbox(&a_token, "").await["items"], json!([]));
    assert_eq!(server.get(&path, &a_token).await.0, StatusCode::NOT_FOUND);

    server.delete(&format!("/agents/{b}"), &owner).await;
    assert_eq!(server.get(&path, &owner).await.1["members"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn lim_1_key_4_message_rate_request_rate_and_chat_scopes() {
    let server = Server::with(|config| {
        config.messages_per_minute = 2;
        config.requests_per_minute = 12;
    })
    .await;
    let owner = server.launch().await;
    let (id, _) = server.agent(&owner, "A").await;
    let chat = server.group(&owner, &[&id]).await;
    let (_, key) = server.post("/api-keys", &owner, json!({"name": "reader", "scopes": ["chats:read"]})).await;
    let key = text(&key["secret"]);
    let path = format!("/chats/{chat}/messages");
    assert_eq!(server.get(&path, &key).await.0, StatusCode::OK);
    assert_eq!(server.post(&path, &key, json!({"text": "no"})).await.0, StatusCode::FORBIDDEN);

    server.say(&owner, &chat, "1").await;
    server.say(&owner, &chat, "2").await;
    let (status, body) = server.post(&path, &owner, json!({"text": "3"})).await;
    assert_eq!((status, code(&body)), (StatusCode::TOO_MANY_REQUESTS, "rate_limited"));

    let mut last = StatusCode::OK;
    for _ in 0..12 {
        last = server.get("/me", &owner).await.0;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(server.get(&path, &key).await.0, StatusCode::OK, "other credentials are unaffected");
}
