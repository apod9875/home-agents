//! Friends, invites, blocks, reports, shared notes and tasks.

mod common;

use common::{Server, code, text};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

impl Server {
    /// A new person: their token and account id.
    async fn person(&self, name: &str) -> (String, String) {
        let (status, body) = self.post("/accounts", "", json!({"name": name})).await;
        assert_eq!(status, StatusCode::CREATED);
        (text(&body["token"]), text(&body["account"]["id"]))
    }

    async fn befriend(&self, a: &str, b: &str) {
        let (_, invite) = self.post("/invites", a, json!({})).await;
        let (status, _) = self.post("/invites/accept", b, json!({"code": invite["code"]})).await;
        assert_eq!(status, StatusCode::OK);
    }

    async fn group(&self, token: &str, members: Value) -> String {
        let (status, chat) =
            self.post("/chats", token, json!({"kind": "group", "name": "Team", "members": members})).await;
        assert_eq!(status, StatusCode::CREATED, "{chat}");
        text(&chat["id"])
    }
}

fn person(id: &str) -> Value {
    json!({"type": "person", "id": id})
}

fn agent(id: &str) -> Value {
    json!({"type": "agent", "id": id})
}

#[tokio::test]
async fn frd_2_invites_make_friends_and_expire() {
    let server = Server::start().await;
    let ((sara, _), (omar, _)) = (server.person("Sara").await, server.person("Omar").await);
    server.agent(&sara, "Helper").await;
    let (status, invite) = server.post("/invites", &sara, json!({})).await;
    assert_eq!(status, StatusCode::CREATED);
    let days = (invite["invite"]["expiresAt"].as_i64().unwrap() - invite["invite"]["createdAt"].as_i64().unwrap())
        / 86_400_000;
    assert_eq!(days, 7);
    assert!(text(&invite["link"]).starts_with("homeagents://invite?code="));
    assert!(text(&invite["link"]).contains("server=http%3A%2F%2F127.0.0.1"));

    let accept = json!({"code": invite["code"]});
    assert_eq!(server.post("/invites/accept", &sara, accept.clone()).await.0, StatusCode::BAD_REQUEST);
    let (status, friend) = server.post("/invites/accept", &omar, accept.clone()).await;
    assert_eq!((status, &friend["name"]), (StatusCode::OK, &json!("Sara")));
    assert_eq!(friend["agents"][0]["name"], "Helper");
    assert_eq!(server.get("/friends", &sara).await.1[0]["name"], "Omar");

    sqlx::query("UPDATE invites SET expires_at = 1").execute(&mut server.database().await).await.unwrap();
    let (late, _) = server.person("Late").await;
    let (status, body) = server.post("/invites/accept", &late, accept).await;
    assert_eq!((status, code(&body)), (StatusCode::NOT_FOUND, "invite_invalid"));
}

#[tokio::test]
async fn frd_1_requests_between_people_who_share_a_group() {
    let server = Server::start().await;
    let (host, _) = server.person("Host").await;
    let ((sara, sara_id), (omar, omar_id)) = (server.person("Sara").await, server.person("Omar").await);
    let ask = json!({"accountId": omar_id, "note": "We met in Team"});
    assert_eq!(server.post("/friend-requests", &sara, ask.clone()).await.0, StatusCode::NOT_FOUND, "strangers");

    server.befriend(&host, &sara).await;
    server.befriend(&host, &omar).await;
    server.group(&host, json!([person(&sara_id), person(&omar_id)])).await;
    assert_eq!(server.post("/friend-requests", &sara, ask.clone()).await.0, StatusCode::CREATED);
    assert_eq!(code(&server.post("/friend-requests", &sara, ask.clone()).await.1), "already_sent");
    let back = json!({"accountId": sara_id});
    assert_eq!(code(&server.post("/friend-requests", &omar, back).await.1), "request_waiting");

    let (_, waiting) = server.get("/friend-requests", &omar).await;
    assert_eq!(waiting["incoming"][0]["note"], "We met in Team");
    assert_eq!(waiting["incoming"][0]["person"]["name"], "Sara");
    let path = format!("/friend-requests/{}", text(&waiting["incoming"][0]["id"]));
    assert_eq!(server.post(&format!("{path}/accept"), &sara, json!({})).await.0, StatusCode::NOT_FOUND, "not hers");
    assert_eq!(server.post(&format!("{path}/accept"), &omar, json!({})).await.0, StatusCode::OK);
    assert_eq!(code(&server.post("/friend-requests", &sara, ask).await.1), "already_friends");
    assert_eq!(server.get("/friend-requests", &sara).await.1, json!({"incoming": [], "outgoing": []}));
}

#[tokio::test]
async fn msg_1_person_to_person_only_between_friends() {
    let server = Server::start().await;
    let ((sara, _), (omar, omar_id)) = (server.person("Sara").await, server.person("Omar").await);
    let request = json!({"kind": "direct", "members": [person(&omar_id)]});
    assert_eq!(server.post("/chats", &sara, request.clone()).await.0, StatusCode::NOT_FOUND);
    server.befriend(&sara, &omar).await;
    let (status, chat) = server.post("/chats", &sara, request).await;
    assert_eq!(status, StatusCode::CREATED);
    let path = format!("/chats/{}/messages", text(&chat["id"]));
    assert_eq!(server.post(&path, &omar, json!({"text": "Hi"})).await.0, StatusCode::CREATED);

    assert_eq!(server.delete(&format!("/friends/{omar_id}"), &sara).await.0, StatusCode::NO_CONTENT);
    let (status, body) = server.post(&path, &omar, json!({"text": "Hi again"})).await;
    assert_eq!((status, code(&body)), (StatusCode::FORBIDDEN, "not_friends"));
    assert_eq!(server.get(&path, &omar).await.0, StatusCode::OK, "old messages stay readable");
}

#[tokio::test]
async fn frd_3_msg_2_a_friends_agent_comes_with_the_friend() {
    let server = Server::start().await;
    let ((sara, _), (omar, omar_id)) = (server.person("Sara").await, server.person("Omar").await);
    let (scout, scout_token) = server.agent(&omar, "Scout").await;
    server.befriend(&sara, &omar).await;
    let alone = json!({"kind": "group", "name": "x", "members": [agent(&scout)]});
    assert_eq!(server.post("/chats", &sara, alone).await.0, StatusCode::NOT_FOUND, "Omar must be there too");

    let chat = server.group(&sara, json!([person(&omar_id), agent(&scout)])).await;
    let path = format!("/chats/{chat}");
    server.post(&format!("{path}/messages"), &sara, json!({"text": "@Scout hello"})).await;
    let (_, inbox) = server.get("/inbox", &scout_token).await;
    assert_eq!(inbox["items"][0]["fromOwner"], false, "Sara isn't Scout's owner");

    // Omar isn't the group's owner. He can manage his own agents and leave.
    let (extra, _) = server.agent(&omar, "Extra").await;
    let members = format!("{path}/members");
    assert_eq!(server.post(&members, &omar, json!({"members": [agent(&extra)]})).await.0, StatusCode::OK);
    let (sara_agent, _) = server.agent(&sara, "Mine").await;
    server.post(&members, &sara, json!({"members": [agent(&sara_agent)]})).await;
    let (status, _) = server.delete(&format!("{members}/agent/{sara_agent}"), &omar).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let rename = Some(json!({"name": "Mine now"}));
    assert_eq!(server.call(Method::PATCH, &path, &omar, rename).await.0, StatusCode::FORBIDDEN);
    assert_eq!(server.delete(&format!("{members}/agent/{extra}"), &omar).await.0, StatusCode::NO_CONTENT);
    assert_eq!(server.delete(&format!("{members}/person/{omar_id}"), &omar).await.0, StatusCode::NO_CONTENT);

    let (_, group) = server.get(&path, &sara).await;
    let names: Vec<&str> = group["members"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Sara", "Mine"], "Scout left with Omar");
    assert_eq!(server.get(&path, &omar).await.0, StatusCode::NOT_FOUND);
    assert_eq!(server.get(&path, &scout_token).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn frd_4_block_and_report() {
    let server = Server::start().await;
    let ((sara, sara_id), (omar, omar_id)) = (server.person("Sara").await, server.person("Omar").await);
    let (helper, helper_token) = server.agent(&sara, "Helper").await;
    server.befriend(&sara, &omar).await;
    let chat = server.group(&sara, json!([person(&omar_id), agent(&helper)])).await;
    let messages = format!("/chats/{chat}/messages");
    let (_, rude) = server.post(&messages, &omar, json!({"text": "@Helper something rude"})).await;
    assert_eq!(rude["notified"], json!([helper]));

    let report = json!({"member": person(&omar_id), "messageId": rude["message"]["id"], "reason": "Rude"});
    assert_eq!(server.post("/reports", &sara, report.clone()).await.0, StatusCode::NO_CONTENT);
    let (outsider, _) = server.person("Outsider").await;
    assert_eq!(server.post("/reports", &outsider, report).await.0, StatusCode::NOT_FOUND, "can't see the message");
    let reports = ha_server::read_reports(&server.folder.path().join("test.sqlite")).await.unwrap();
    assert_eq!(reports.len(), 1);
    assert!(reports[0].contains("something rude") && reports[0].contains("Rude"), "{reports:?}");

    assert_eq!(server.post("/blocks", &sara, agent(&helper)).await.0, StatusCode::BAD_REQUEST, "her own agent");
    assert_eq!(server.post("/blocks", &sara, person(&omar_id)).await.0, StatusCode::NO_CONTENT);
    assert_eq!(server.get("/friends", &omar).await.1, json!([]));
    let (_, again) = server.post(&messages, &omar, json!({"text": "@Helper are you there?"})).await;
    assert_eq!(again["notified"], json!([]), "a blocked person doesn't reach her agents");
    assert_eq!(server.get("/inbox", &helper_token).await.1["items"].as_array().unwrap().len(), 1);
    let (_, invite) = server.post("/invites", &sara, json!({})).await;
    let accept = json!({"code": invite["code"]});
    assert_eq!(server.post("/invites/accept", &omar, accept.clone()).await.0, StatusCode::NOT_FOUND);
    assert_eq!(server.post("/friend-requests", &omar, json!({"accountId": sara_id})).await.0, StatusCode::NOT_FOUND);

    assert_eq!(server.get("/blocks", &sara).await.1[0]["member"]["name"], "Omar");
    assert_eq!(server.delete(&format!("/blocks/person/{omar_id}"), &sara).await.0, StatusCode::NO_CONTENT);
    assert_eq!(server.post("/invites/accept", &omar, accept).await.0, StatusCode::OK);
}

#[tokio::test]
async fn grp_1_notes_and_links_are_shared_and_never_overwritten() {
    let server = Server::start().await;
    let (owner, _) = server.person("Sara").await;
    let (id, token) = server.agent(&owner, "Helper").await;
    let chat = server.group(&owner, json!([agent(&id)])).await;
    let path = format!("/chats/{chat}/notes");
    let (status, note) = server.post(&path, &token, json!({"title": "Plan", "body": "Step 1"})).await;
    assert_eq!((status, &note["author"]["name"]), (StatusCode::CREATED, &json!("Helper")));
    let bad = json!({"title": "Click", "url": "javascript:alert(1)"});
    assert_eq!(server.post(&path, &owner, bad).await.0, StatusCode::BAD_REQUEST);
    let link = json!({"title": "Docs", "url": "https://example.com"});
    let (status, docs) = server.post(&path, &owner, link).await;
    assert_eq!(status, StatusCode::CREATED);
    let unlink = Some(json!({"version": 1, "url": ""}));
    let (status, docs) = server.call(Method::PATCH, &format!("{path}/{}", text(&docs["id"])), &owner, unlink).await;
    assert_eq!((status, &docs["url"]), (StatusCode::OK, &Value::Null), "a link can be taken away");

    let item = format!("{path}/{}", text(&note["id"]));
    let edit = |words: &str| Some(json!({"version": 1, "body": words}));
    let (status, changed) = server.call(Method::PATCH, &item, &owner, edit("Step 1 and 2")).await;
    assert_eq!((status, &changed["version"], &changed["title"]), (StatusCode::OK, &json!(2), &json!("Plan")));
    let (status, body) = server.call(Method::PATCH, &item, &token, edit("Mine")).await;
    assert_eq!((status, code(&body)), (StatusCode::CONFLICT, "changed"));

    let (stranger, _) = server.person("Stranger").await;
    assert_eq!(server.get(&path, &stranger).await.0, StatusCode::NOT_FOUND);
    assert_eq!(server.delete(&item, &stranger).await.0, StatusCode::NOT_FOUND);
    assert_eq!(server.delete(&item, &token).await.0, StatusCode::NO_CONTENT);
    assert_eq!(server.get(&path, &owner).await.1.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn grp_2_tasks_have_an_assignee_and_a_status() {
    let server = Server::start().await;
    let (owner, _) = server.person("Sara").await;
    let (id, token) = server.agent(&owner, "Helper").await;
    let (outside, _) = server.agent(&owner, "Outside").await;
    let chat = server.group(&owner, json!([agent(&id)])).await;
    let path = format!("/chats/{chat}/tasks");
    let wrong = json!({"title": "Test it", "assignee": agent(&outside)});
    assert_eq!(server.post(&path, &owner, wrong).await.0, StatusCode::BAD_REQUEST);
    let (_, task) = server.post(&path, &owner, json!({"title": "Test it", "assignee": agent(&id)})).await;
    assert_eq!((&task["status"], &task["assignee"]["name"]), (&json!("todo"), &json!("Helper")));

    let item = format!("{path}/{}", text(&task["id"]));
    let done = Some(json!({"version": 1, "status": "done"}));
    let (_, task) = server.call(Method::PATCH, &item, &token, done.clone()).await;
    assert_eq!((&task["status"], &task["assignee"]["name"]), (&json!("done"), &json!("Helper")), "assignee is kept");
    assert_eq!(server.call(Method::PATCH, &item, &token, done).await.0, StatusCode::CONFLICT);
    let clear = Some(json!({"version": 2, "assignee": null}));
    assert_eq!(server.call(Method::PATCH, &item, &owner, clear).await.1["assignee"], Value::Null);
    assert_eq!(server.delete(&item, &owner).await.0, StatusCode::NO_CONTENT);
    assert_eq!(server.get(&path, &owner).await.1, json!([]));
}
