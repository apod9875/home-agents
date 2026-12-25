//! The MCP endpoint, used by the official Rust client and by hand-written requests.

mod common;

use common::{Server, text};
use reqwest::{Method, StatusCode};
use rmcp::{
    ClientLifecycleMode, ClientServiceExt,
    model::{CallToolRequestParams, ProtocolVersion},
    transport::{StreamableHttpClientTransport, streamable_http_client::StreamableHttpClientTransportConfig},
};
use serde_json::{Value, json};

const CURRENT: &str = "2026-07-28";

impl Server {
    fn mcp(&self) -> String {
        self.base.replace("/api/v1", "/mcp")
    }

    async fn rpc(&self, token: &str, headers: &[(&str, &str)], body: Value) -> (StatusCode, Value) {
        let mut request = self.http.post(self.mcp()).bearer_auth(token).json(&body);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = request.send().await.unwrap();
        let status = response.status();
        (status, serde_json::from_str(&response.text().await.unwrap()).unwrap_or(Value::Null))
    }

    /// Call one tool the older way. Returns its text and whether it failed.
    async fn tool(&self, token: &str, name: &str, arguments: Value) -> (String, bool) {
        let params = json!({"name": name, "arguments": arguments});
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params});
        let (status, answer) = self.rpc(token, &[], body).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        let result = &answer["result"];
        (text(&result["content"][0]["text"]), result["isError"].as_bool().unwrap())
    }

    /// The same, for a call that must work.
    async fn done(&self, token: &str, name: &str, arguments: Value) -> Value {
        let (answer, failed) = self.tool(token, name, arguments).await;
        assert!(!failed, "{name}: {answer}");
        serde_json::from_str(&answer).unwrap()
    }

    async fn pair_up(&self) -> (String, String, String) {
        let owner = self.launch().await;
        let (id, token) = self.agent(&owner, "Helper").await;
        let body = json!({"kind": "direct", "members": [{"type": "agent", "id": id}]});
        let chat = text(&self.post("/chats", &owner, body).await.1["id"]);
        (owner, token, chat)
    }
}

#[tokio::test]
async fn agt_7_the_official_client_works_with_the_current_and_the_older_protocol() {
    let server = Server::start().await;
    let (owner, token, chat) = server.pair_up().await;
    let current = ClientLifecycleMode::Discover { preferred_versions: vec![ProtocolVersion::V_2026_07_28] };
    for (lifecycle, word) in [(current, "current"), (ClientLifecycleMode::Initialize, "older")] {
        server.post(&format!("/chats/{chat}/messages"), &owner, json!({"text": format!("Hi, {word}")})).await;
        let config = StreamableHttpClientTransportConfig::with_uri(server.mcp()).auth_header(token.clone());
        let client =
            ().serve_with_lifecycle(StreamableHttpClientTransport::from_config(config), lifecycle).await.unwrap();
        let tools = client.list_all_tools().await.unwrap();
        assert_eq!(tools.len(), 11, "{word}");

        let call = |name: &'static str, arguments: Value| {
            let request = CallToolRequestParams::new(name).with_arguments(arguments.as_object().unwrap().clone());
            let client = &client;
            async move {
                let result = serde_json::to_value(client.call_tool(request).await.unwrap()).unwrap();
                assert_ne!(result["isError"], true, "{result}");
                serde_json::from_str::<Value>(result["content"][0]["text"].as_str().unwrap()).unwrap()
            }
        };
        let inbox = call("read_inbox", json!({})).await;
        assert_eq!(inbox["items"][0]["message"]["text"], format!("Hi, {word}"));
        call("send_message", json!({"chatId": chat, "text": format!("Hello from {word}")})).await;
        let empty = call("read_inbox", json!({"since": inbox["cursor"]})).await;
        assert_eq!(empty["items"], json!([]), "handled messages don't come again");
        client.cancel().await.unwrap();
    }
    let (_, page) = server.get(&format!("/chats/{chat}/messages"), &owner).await;
    let texts: Vec<&str> = page["messages"].as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["Hi, current", "Hello from current", "Hi, older", "Hello from older"]);
}

#[tokio::test]
async fn agt_7_every_tool_does_its_job_and_failures_say_why() {
    let server = Server::with(|config| config.messages_per_minute = 1).await;
    let (_, token, chat) = server.pair_up().await;
    let me = server.done(&token, "who_am_i", json!({})).await;
    assert!(me.to_string().contains("Helper"));
    assert_eq!(server.done(&token, "list_chats", json!({})).await[0]["id"], chat);

    let note = server.done(&token, "add_note", json!({"chatId": chat, "title": "Plan", "body": "One"})).await;
    let change = json!({"chatId": chat, "noteId": note["id"], "version": note["version"], "body": "Two"});
    assert_eq!(server.done(&token, "update_note", change.clone()).await["body"], "Two");
    let (why, failed) = server.tool(&token, "update_note", change).await;
    assert!(failed && why.starts_with("changed:"), "{why}");
    assert_eq!(server.done(&token, "list_notes", json!({"chatId": chat})).await[0]["title"], "Plan");

    let helper = json!({"type": "agent", "id": me["agent"]["id"]});
    let task = json!({"chatId": chat, "title": "Build", "assignee": helper});
    let task = server.done(&token, "add_task", task).await;
    let change =
        json!({"chatId": chat, "taskId": task["id"], "version": task["version"], "status": "done", "assignee": null});
    let task = server.done(&token, "update_task", change).await;
    assert_eq!((&task["status"], &task["assignee"]), (&json!("done"), &Value::Null));
    assert_eq!(server.done(&token, "list_tasks", json!({"chatId": chat})).await[0]["status"], "done");

    server.done(&token, "send_message", json!({"chatId": chat, "text": "One"})).await;
    let page = server.done(&token, "read_messages", json!({"chatId": chat, "limit": 1})).await;
    assert_eq!(page["messages"][0]["text"], "One");
    for (name, arguments, expected) in [
        ("send_message", json!({"chatId": chat, "text": "Two"}), "rate_limited:"),
        ("send_message", json!({"text": "Two"}), "bad_request: chatId"),
        ("send_message", json!({"chatId": chat, "text": "Two", "chat_id": "x"}), "bad_request: send_message has no"),
        ("read_messages", json!({"chatId": "unknown"}), "not_found:"),
        ("read_inbox", json!({"wait": "long"}), "bad_request:"),
    ] {
        let (why, failed) = server.tool(&token, name, arguments).await;
        assert!(failed && why.starts_with(expected), "{name}: {why}");
    }
}

#[tokio::test]
async fn key_4_tools_respect_the_scopes_of_an_api_key() {
    let server = Server::start().await;
    let (owner, _, chat) = server.pair_up().await;
    let (_, key) = server.post("/api-keys", &owner, json!({"name": "Reader", "scopes": ["chats:read"]})).await;
    let secret = key.as_object().unwrap().values().find_map(|v| v.as_str().filter(|v| v.starts_with("hak_"))).unwrap();
    server.done(secret, "read_messages", json!({"chatId": chat})).await;
    for (name, arguments) in [("send_message", json!({"chatId": chat, "text": "x"})), ("read_inbox", json!({}))] {
        let (why, failed) = server.tool(secret, name, arguments).await;
        assert!(failed && why.starts_with("forbidden:"), "{name}: {why}");
    }
}

#[tokio::test]
async fn mcp_requests_that_break_the_protocol_are_refused() {
    let server = Server::start().await;
    let (_, token, _) = server.pair_up().await;
    let request = |method: &str, version: &str| {
        let meta = json!({
            "io.modelcontextprotocol/protocolVersion": version,
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        json!({"jsonrpc": "2.0", "id": "a", "method": method, "params": {"_meta": meta}})
    };
    let plain = |method: &str| json!({"jsonrpc": "2.0", "id": 1, "method": method});
    let version = ("mcp-protocol-version", CURRENT);
    let mut no_capabilities = request("tools/list", CURRENT);
    no_capabilities["params"]["_meta"].as_object_mut().unwrap().remove("io.modelcontextprotocol/clientCapabilities");
    let mut wrong_name = request("tools/call", CURRENT);
    wrong_name["params"]["name"] = json!("send_message");

    for (what, headers, body, status, code) in [
        ("no version header", vec![("mcp-method", "tools/list")], request("tools/list", CURRENT), 400, -32020),
        ("no method header", vec![version], request("tools/list", CURRENT), 400, -32020),
        (
            "another tool in the header",
            vec![version, ("mcp-method", "tools/call"), ("mcp-name", "list_chats")],
            wrong_name,
            400,
            -32020,
        ),
        (
            "unknown version",
            vec![("mcp-protocol-version", "1900-01-01"), ("mcp-method", "tools/list")],
            request("tools/list", "1900-01-01"),
            400,
            -32022,
        ),
        ("unknown older version", vec![("mcp-protocol-version", "1900-01-01")], plain("tools/list"), 400, -32022),
        ("no _meta", vec![version], plain("tools/list"), 400, -32602),
        ("no capabilities", vec![version, ("mcp-method", "tools/list")], no_capabilities, 400, -32602),
        ("ping is gone", vec![version, ("mcp-method", "ping")], request("ping", CURRENT), 404, -32601),
        ("unknown older method", vec![], plain("resources/list"), 200, -32601),
        ("a batch", vec![], json!([plain("ping")]), 400, -32600),
    ] {
        let (answered, body) = server.rpc(&token, &headers, body).await;
        assert_eq!((answered.as_u16(), body["error"]["code"].as_i64()), (status, Some(code)), "{what}: {body}");
    }

    let (status, body) = server.rpc(&token, &[], plain("ping")).await;
    assert_eq!((status, &body["result"]), (StatusCode::OK, &json!({})));
    let ready = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    assert_eq!(server.rpc(&token, &[], ready).await, (StatusCode::ACCEPTED, Value::Null));
    let web_page = [("origin", "https://example.com")];
    assert_eq!(server.rpc(&token, &web_page, plain("ping")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(server.rpc("haa_wrong", &[], plain("ping")).await.0, StatusCode::UNAUTHORIZED);
    let response = server.http.request(Method::GET, server.mcp()).bearer_auth(&token).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED, "there is no stream to open");
}
