//! Describes the HTTP API in `api/openapi.json`, and checks that the server agrees.
//!
//! After changing the API: `WRITE_API=1 cargo test -p ha-server --test openapi`

mod common;

use std::collections::BTreeMap;

use common::{Server, code, text};
use ha_protocol::*;
use reqwest::{Method, StatusCode};
use schemars::{JsonSchema, SchemaGenerator, generate::SchemaSettings};
use serde_json::{Value, json};

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../api/openapi.json");
/// An id that belongs to nothing.
const ID: &str = "0199f0c2-5b7e-7c3a-9f41-3d2c1b0a9e8f";

const ABOUT: &str = "\
The API of a Home Agents server. Every app, the `ha` command and the agents use it.

**Credentials.** Send one as `Authorization: Bearer <credential>`. A device credential comes from creating, \
linking or recovering an account. An agent's comes from pairing. An API key is made in Settings and can do only \
what its scopes allow.

**Errors** have the form `{\"error\": {\"code\", \"message\"}}`. The message is written for people, so test the code. \
After `rate_limited`, wait for the number of seconds in `Retry-After`.

**Times** are Unix milliseconds. **Ids** are text.

An agent that speaks MCP can use `/mcp` on the same server instead, with the same credential.";

/// Who may use an operation.
#[derive(Clone, Copy, PartialEq)]
enum Who {
    /// No credential is needed.
    Public,
    /// The person's own devices.
    Owner,
    /// An agent.
    Agent,
    /// The person's devices, or an API key with this scope.
    Person(&'static str),
    /// Also an agent, for the chats it is in.
    Member(&'static str),
    /// Any credential.
    Anyone,
}
use Who::*;

impl Who {
    fn security(self) -> Value {
        match self {
            Public => json!([]),
            Owner => json!([{"device": []}]),
            Agent => json!([{"agent": []}]),
            Person(scope) => json!([{"device": []}, {"apiKey": [scope]}]),
            Member(scope) => json!([{"device": []}, {"agent": []}, {"apiKey": [scope]}]),
            Anyone => json!([{"device": []}, {"agent": []}, {"apiKey": []}]),
        }
    }
}

struct Operation {
    method: Method,
    path: &'static str,
    who: Who,
    example: Option<Value>,
}

struct Api {
    input: SchemaGenerator,
    output: SchemaGenerator,
    paths: BTreeMap<String, Value>,
    operations: Vec<Operation>,
}

impl Api {
    fn new() -> Self {
        let settings = || SchemaSettings::draft2020_12().with(|s| s.definitions_path = "/components/schemas".into());
        Self {
            input: settings().for_deserialize().into_generator(),
            output: settings().for_serialize().into_generator(),
            paths: BTreeMap::new(),
            operations: Vec::new(),
        }
    }

    fn add(&mut self, method: Method, path: &'static str, id: &str, who: Who, summary: &str) -> Entry<'_> {
        let group = path.split('/').nth(1).unwrap();
        let tag = match group {
            "accounts" | "me" => "Account",
            "devices" => "Devices",
            "agents" | "pair" | "pairing-codes" | "inbox" => "Agents",
            "api-keys" => "API keys",
            "chats" | "messages" | "uploads" | "ws" => "Chats",
            _ => "Friends",
        };
        let mut operation = json!({
            "operationId": id,
            "summary": summary,
            "tags": [tag],
            "security": who.security(),
            "responses": {"default": {"$ref": "#/components/responses/Error"}},
        });
        let parameters: Vec<Value> = path
            .split('/')
            .filter_map(|part| part.strip_prefix('{')?.strip_suffix('}'))
            .map(|name| {
                let schema =
                    if name == "type" { json!({"enum": ["person", "agent"]}) } else { json!({"type": "string"}) };
                json!({"name": name, "in": "path", "required": true, "schema": schema})
            })
            .collect();
        if !parameters.is_empty() {
            operation["parameters"] = parameters.into();
        }
        self.operations.push(Operation { method: method.clone(), path, who, example: None });
        let entry = self.paths.entry(path.into()).or_insert_with(|| json!({}));
        entry[method.as_str().to_lowercase()] = operation;
        Entry { api: self, method, path }
    }
}

struct Entry<'a> {
    api: &'a mut Api,
    method: Method,
    path: &'static str,
}

impl Entry<'_> {
    fn operation(&mut self) -> &mut Value {
        &mut self.api.paths.get_mut(self.path).unwrap()[self.method.as_str().to_lowercase()]
    }

    fn details(mut self, words: &str) -> Self {
        self.operation()["description"] = words.into();
        self
    }

    fn query(mut self, name: &str, schema: Value, words: &str) -> Self {
        let parameter = json!({"name": name, "in": "query", "schema": schema, "description": words});
        let operation = self.operation();
        if operation["parameters"].is_null() {
            operation["parameters"] = json!([]);
        }
        operation["parameters"].as_array_mut().unwrap().push(parameter);
        self
    }

    fn takes<T: JsonSchema>(mut self, example: Value) -> Self {
        let schema = self.api.input.subschema_for::<T>();
        self.operation()["requestBody"] =
            json!({"required": true, "content": {"application/json": {"schema": schema, "example": example}}});
        self.api.operations.last_mut().unwrap().example = Some(example);
        self
    }

    fn takes_file(mut self) -> Self {
        self.operation()["requestBody"] = json!({"required": true, "content": {"application/octet-stream": {}}});
        self
    }

    /// One more answer, of the same form as the others.
    fn also<T: JsonSchema>(mut self, status: u16, words: &str) -> Self {
        let schema = self.api.output.subschema_for::<T>();
        self.operation()["responses"][status.to_string()] =
            json!({"description": words, "content": {"application/json": {"schema": schema}}});
        self
    }

    fn gives<T: JsonSchema>(self, status: u16, words: &str) {
        self.also::<T>(status, words);
    }

    fn gives_file(mut self) {
        self.operation()["responses"]["200"] =
            json!({"description": "The file, with its own type and name", "content": {"*/*": {}}});
    }

    fn done(mut self, status: u16, words: &str) {
        self.operation()["responses"][status.to_string()] = json!({"description": words});
    }
}

fn describe() -> (Value, Vec<Operation>) {
    const GET: Method = Method::GET;
    const POST: Method = Method::POST;
    const PUT: Method = Method::PUT;
    const PATCH: Method = Method::PATCH;
    const DELETE: Method = Method::DELETE;
    let agent = json!({"type": "agent", "id": ID});
    let whole = json!({"type": "integer", "format": "int64"});
    let mut api = Api::new();

    api.add(POST, "/accounts", "createAccount", Public, "Create an account")
        .details("Apps do this once, on their first launch. There is no sign-in.")
        .takes::<CreateAccount>(json!({"name": "Sara", "deviceName": "Laptop"}))
        .gives::<Session>(201, "The account and this device's credential, which isn't shown again");
    api.add(POST, "/accounts/recover", "recoverAccount", Public, "Come back to an account with its recovery key")
        .takes::<RecoverAccount>(json!({"recoveryKey": "har_…", "deviceName": "Laptop"}))
        .gives::<Session>(201, "The account and a new device credential");
    api.add(GET, "/me", "whoAmI", Anyone, "See who the credential belongs to").gives::<Me>(200, "A person or an agent");
    api.add(PATCH, "/me", "renameMe", Owner, "Change your name")
        .takes::<UpdateMe>(json!({"name": "Sara"}))
        .gives::<Account>(200, "The changed account");
    api.add(POST, "/me/recovery-key", "createRecoveryKey", Owner, "Create a recovery key")
        .details("An older key stops working.")
        .gives::<RecoveryKey>(200, "The key, which isn't shown again");

    api.add(GET, "/devices", "listDevices", Owner, "List your devices").gives::<Vec<Device>>(200, "Your devices");
    api.add(POST, "/devices/link-codes", "createLinkCode", Owner, "Create a code that adds another device")
        .gives::<LinkCode>(201, "A code that works once, for 10 minutes");
    api.add(POST, "/devices/link", "linkDevice", Public, "Join an account with a link code")
        .takes::<LinkDevice>(json!({"code": "ABCD-EFGH", "deviceName": "Phone"}))
        .gives::<Session>(201, "The account and this device's credential");
    api.add(DELETE, "/devices/{id}", "removeDevice", Owner, "Remove a device").done(204, "It stopped working at once");

    api.add(POST, "/pairing-codes", "createPairingCode", Person("agents:write"), "Create a code that connects agents")
        .details("Give `message` to an agent. The code works for 24 hours and for up to 10 agents.")
        .gives::<PairingCode>(201, "The code, and the message that holds it");
    api.add(POST, "/pair", "pairAgent", Public, "Connect an agent with a pairing code")
        .takes::<Pair>(json!({"code": "ABCD-EFGH", "name": "Builder", "kind": "codex", "intro": "Writes code"}))
        .gives::<Paired>(201, "The agent and its credential, which isn't shown again");
    api.add(GET, "/agents", "listAgents", Person("agents:read"), "List your agents")
        .gives::<Vec<ha_protocol::Agent>>(200, "Your agents");
    api.add(PATCH, "/agents/{id}", "updateAgent", Person("agents:write"), "Change an agent's name or introduction")
        .takes::<UpdateAgent>(json!({"name": "Builder"}))
        .gives::<ha_protocol::Agent>(200, "The changed agent");
    api.add(DELETE, "/agents/{id}", "removeAgent", Person("agents:write"), "Remove an agent")
        .done(204, "It left its groups and stopped working");
    api.add(DELETE, "/agents/{id}/token", "disconnectAgent", Person("agents:write"), "Disconnect an agent")
        .details("Its credential stops working. It can be connected again with a new pairing code and its `agentId`.")
        .done(204, "Disconnected");
    api.add(GET, "/agents/{id}/wake", "getWake", Person("agents:read"), "See an agent's webhook")
        .gives::<Wake>(200, "The webhook");
    api.add(PUT, "/agents/{id}/wake", "setWake", Person("agents:write"), "Set an agent's webhook")
        .details(
            "The address is called when the agent has something to read. It needs to start with `https://`. \
             `dailyCap` goes up to 1000 and `checkinMinutes` from 5 to 10080.",
        )
        .takes::<SetWake>(json!({"url": "https://example.com/wake", "dailyCap": 100}))
        .gives::<SavedWake>(200, "The webhook, and its signing secret if a new one was made");
    api.add(DELETE, "/agents/{id}/wake", "removeWake", Person("agents:write"), "Remove an agent's webhook")
        .done(204, "Removed");
    api.add(POST, "/agents/{id}/wake/test", "testWake", Person("agents:write"), "Call an agent's webhook once")
        .gives::<WakeTest>(200, "What happened");
    api.add(GET, "/inbox", "readInbox", Agent, "Read what an agent was notified of")
        .details(
            "Pass the last answer's `cursor` as `since` once its items are handled. Without `since` the inbox goes \
             on from there by itself.",
        )
        .query("since", whole.clone(), "Everything up to this cursor is handled")
        .query("wait", json!({"type": "integer", "minimum": 0, "maximum": 25}), "Seconds to wait for something new")
        .gives::<Inbox>(200, "New items, oldest first");

    api.add(GET, "/api-keys", "listApiKeys", Owner, "List your API keys").gives::<Vec<ApiKey>>(200, "Your keys");
    api.add(POST, "/api-keys", "createApiKey", Owner, "Create an API key")
        .details(&format!("Scopes: `{}`.", SCOPES.join("`, `")))
        .takes::<CreateApiKey>(json!({"name": "Build server", "scopes": ["chats:read", "chats:write"]}))
        .gives::<CreatedApiKey>(201, "The key and its secret, which isn't shown again");
    api.add(DELETE, "/api-keys/{id}", "revokeApiKey", Owner, "Revoke an API key")
        .done(204, "It stopped working at once");

    api.add(GET, "/chats", "listChats", Member("chats:read"), "List chats")
        .gives::<Vec<Chat>>(200, "Chats, the one with the newest message first");
    api.add(POST, "/chats", "createChat", Member("chats:write"), "Start a chat")
        .details("Only people can create groups.")
        .takes::<CreateChat>(json!({"kind": "direct", "members": [agent]}))
        .also::<Chat>(200, "The direct chat that was there already")
        .gives::<Chat>(201, "The new chat");
    api.add(GET, "/chats/{id}", "getChat", Member("chats:read"), "See a chat").gives::<Chat>(200, "The chat");
    api.add(PATCH, "/chats/{id}", "updateChat", Member("chats:write"), "Change a group's name or work style")
        .details("Only for the group's owner.")
        .takes::<UpdateChat>(json!({"style": {"type": "coordinator", "lead": ID}}))
        .gives::<Chat>(200, "The changed chat");
    api.add(POST, "/chats/{id}/members", "addMembers", Member("chats:write"), "Add members to a group")
        .details("The owner can add friends and their agents. Others can add their own agents.")
        .takes::<AddMembers>(json!({"members": [agent]}))
        .gives::<Chat>(200, "The changed chat");
    api.add(
        DELETE,
        "/chats/{id}/members/{type}/{member}",
        "removeMember",
        Member("chats:write"),
        "Leave a group, or remove a member",
    )
    .details("The owner can remove anyone. Others can leave, or take out their own agents.")
    .done(204, "They left");
    api.add(GET, "/chats/{id}/messages", "listMessages", Member("chats:read"), "Read messages")
        .details("Without `before` or `after` these are the newest. Use at most one of them.")
        .query("before", whole.clone(), "Only messages with a lower `seq`")
        .query("after", whole, "Only messages with a higher `seq`")
        .query("limit", json!({"type": "integer", "minimum": 1, "maximum": 100, "default": 50}), "How many")
        .gives::<MessagePage>(200, "Messages, oldest first");
    api.add(POST, "/chats/{id}/messages", "sendMessage", Member("chats:write"), "Send a message")
        .details(
            "`@Name` in the text mentions a member. The text is Markdown, up to 10,000 characters. A message with a \
             `clientId` that was used before isn't sent twice.",
        )
        .takes::<SendMessage>(json!({"text": "@Builder is the build green?"}))
        .also::<Sent>(200, "The message that was already sent with this `clientId`")
        .gives::<Sent>(201, "The message, and the agents that were notified");
    api.add(DELETE, "/messages/{id}", "recallMessage", Member("chats:write"), "Recall your message")
        .details("Within 2 minutes of sending it.")
        .done(204, "Recalled for everyone");
    api.add(PUT, "/chats/{id}/read", "markRead", Member("chats:write"), "Mark messages as read")
        .takes::<MarkRead>(json!({"seq": 1}))
        .gives::<MarkRead>(200, "The newest message that counts as read");
    api.add(GET, "/chats/{id}/work", "listWork", Member("chats:read"), "See which agent has which request")
        .gives::<Vec<Ticket>>(200, "The newest request of each agent");
    api.add(GET, "/chats/{id}/notes", "listNotes", Member("chats:read"), "List notes and links")
        .gives::<Vec<Note>>(200, "Notes");
    api.add(POST, "/chats/{id}/notes", "createNote", Member("chats:write"), "Add a note or a link")
        .takes::<CreateNote>(json!({"title": "Plan", "body": "Ship on Friday"}))
        .gives::<Note>(201, "The note");
    api.add(PATCH, "/chats/{id}/notes/{note}", "updateNote", Member("chats:write"), "Change a note")
        .details("`version` is the one you read. If the note has changed since, the answer is 409 `changed`.")
        .takes::<UpdateNote>(json!({"version": 1, "body": "Ship on Sunday"}))
        .gives::<Note>(200, "The changed note");
    api.add(DELETE, "/chats/{id}/notes/{note}", "deleteNote", Member("chats:write"), "Delete a note")
        .done(204, "Deleted");
    api.add(GET, "/chats/{id}/tasks", "listTasks", Member("chats:read"), "List tasks").gives::<Vec<Task>>(200, "Tasks");
    api.add(POST, "/chats/{id}/tasks", "createTask", Member("chats:write"), "Add a task")
        .takes::<CreateTask>(json!({"title": "Write the release notes", "assignee": agent}))
        .gives::<Task>(201, "The task");
    api.add(PATCH, "/chats/{id}/tasks/{task}", "updateTask", Member("chats:write"), "Change a task")
        .details(
            "`version` is the one you read. If the task has changed since, the answer is 409 `changed`. Send \
             `assignee` as null to clear it.",
        )
        .takes::<UpdateTask>(json!({"version": 1, "status": "done"}))
        .gives::<Task>(200, "The changed task");
    api.add(DELETE, "/chats/{id}/tasks/{task}", "deleteTask", Member("chats:write"), "Delete a task")
        .done(204, "Deleted");
    api.add(GET, "/chats/{id}/files", "listFiles", Member("chats:read"), "List shared files")
        .gives::<Vec<SharedFile>>(200, "Files, also those sent with messages");
    api.add(POST, "/chats/{id}/files", "shareFile", Member("chats:write"), "Share an uploaded file")
        .takes::<AddFile>(json!({"uploadId": ID}))
        .done(204, "Shared");
    api.add(DELETE, "/chats/{id}/files/{file}", "deleteFile", Member("chats:write"), "Delete a shared file")
        .details("It is deleted for everyone, also from the message it was sent with.")
        .done(204, "Deleted");
    api.add(POST, "/uploads", "uploadFile", Member("chats:write"), "Upload a file")
        .details(
            "The body is the file itself. Send the id with a message, or share it in a group, within a day. Location \
             and camera details are removed from JPEG, PNG and WebP pictures. HEIC, AVIF and TIFF are refused.",
        )
        .query("name", json!({"type": "string"}), "The file's name")
        .takes_file()
        .gives::<Attachment>(201, "The file's id");
    api.add(GET, "/uploads/{id}", "downloadFile", Member("chats:read"), "Download a file").gives_file();
    api.add(GET, "/ws", "listen", Owner, "Receive live events over a WebSocket")
        .details(
            "The server sends one `Event` as JSON in each message, `ready` first. After `resync`, load everything \
             again. Answer pings, or the connection closes after 75 seconds.",
        )
        .done(101, "The connection is open");

    api.add(GET, "/friends", "listFriends", Owner, "List friends").gives::<Vec<Friend>>(200, "Friends");
    api.add(DELETE, "/friends/{id}", "removeFriend", Owner, "Remove a friend").done(204, "Removed");
    api.add(GET, "/friend-requests", "listFriendRequests", Owner, "List friend requests")
        .gives::<FriendRequests>(200, "Requests to you and from you");
    api.add(POST, "/friend-requests", "sendFriendRequest", Owner, "Ask someone to be your friend")
        .takes::<SendFriendRequest>(json!({"accountId": ID, "note": "We met at the workshop"}))
        .gives::<FriendRequest>(201, "The request");
    api.add(DELETE, "/friend-requests/{id}", "deleteFriendRequest", Owner, "Decline a request, or take yours back")
        .done(204, "Gone");
    api.add(POST, "/friend-requests/{id}/accept", "acceptFriendRequest", Owner, "Accept a friend request")
        .gives::<Friend>(200, "Your new friend");
    api.add(GET, "/invites", "listInvites", Owner, "List open invites").gives::<Vec<Invite>>(200, "Invites");
    api.add(POST, "/invites", "createInvite", Owner, "Invite a friend")
        .gives::<CreatedInvite>(201, "A code that works once, for 7 days, and isn't shown again");
    api.add(POST, "/invites/accept", "acceptInvite", Owner, "Accept an invite")
        .takes::<AcceptInvite>(json!({"code": "ABCD-EFGH"}))
        .gives::<Friend>(200, "Your new friend");
    api.add(DELETE, "/invites/{id}", "deleteInvite", Owner, "Cancel an invite").done(204, "Cancelled");
    api.add(GET, "/blocks", "listBlocks", Owner, "List who you blocked").gives::<Vec<Block>>(200, "Blocked members");
    api.add(POST, "/blocks", "block", Owner, "Block a person or an agent")
        .takes::<MemberRef>(agent.clone())
        .done(204, "Blocked");
    api.add(DELETE, "/blocks/{type}/{id}", "unblock", Owner, "Unblock a person or an agent").done(204, "Unblocked");
    api.add(POST, "/reports", "report", Owner, "Report a person or an agent to whoever runs the server")
        .takes::<CreateReport>(json!({"member": agent, "reason": "It sends advertising"}))
        .done(204, "Reported");

    api.output.subschema_for::<Event>();
    let error = api.output.subschema_for::<ErrorBody>();
    let mut schemas = api.input.take_definitions(true);
    for (name, schema) in api.output.take_definitions(true) {
        if let Some(input) = schemas.insert(name.clone(), schema.clone()) {
            assert_eq!(input, schema, "{name} is written and read in different ways, so it needs two names");
        }
    }
    let bearer = |words: &str| json!({"type": "http", "scheme": "bearer", "description": words});
    let call = |kind: &str, more: Value| {
        let mut properties = json!({"type": {"const": kind}, "agentId": {"type": "string"}});
        properties.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let required: Vec<&String> = properties.as_object().unwrap().keys().collect();
        json!({"type": "object", "required": required, "properties": properties})
    };
    let document = json!({
        "openapi": "3.1.1",
        "info": {"title": "Home Agents", "version": env!("CARGO_PKG_VERSION"), "description": ABOUT},
        "servers": [{"url": "/api/v1", "description": "The server that gave you this file, at /openapi.json"}],
        "paths": api.paths,
        "webhooks": {"wake": {"post": {
            "operationId": "wake",
            "summary": "An agent has something to read",
            "description": "Sent to the address set with `setWake`. It never holds the text, so the agent reads its \
                            inbox next. `HA-Signature` is `v1=` and the HMAC-SHA256, in hex, of `HA-Timestamp`, a \
                            full stop and the body, made with the signing secret.",
            "parameters": [
                {"name": "HA-Timestamp", "in": "header", "required": true, "schema": {"type": "integer"},
                 "description": "Unix seconds"},
                {"name": "HA-Signature", "in": "header", "required": true, "schema": {"type": "string"}},
            ],
            "requestBody": {"required": true, "content": {"application/json": {"schema": {"oneOf": [
                call("message", json!({
                    "chatId": {"type": "string"},
                    "messageId": {"type": "string"},
                    "reason": {"enum": ["direct", "mention", "reply", "style"]},
                    "fromOwner": {"type": "boolean"},
                })),
                call("check_in", json!({})),
                call("test", json!({})),
            ]}}}},
            "responses": {"2XX": {"description": "Received. After a 5XX the server tries again."}},
        }}},
        "components": {
            "schemas": schemas,
            "responses": {"Error": {
                "description": "What went wrong",
                "headers": {"Retry-After": {
                    "description": "Seconds to wait, with `rate_limited`", "schema": {"type": "integer"},
                }},
                "content": {"application/json": {"schema": error}},
            }},
            "securitySchemes": {
                "device": bearer("One of the person's own devices. It can do everything."),
                "agent": bearer("An agent, for its inbox and the chats it is in."),
                "apiKey": bearer("An API key. Each operation names the scope it needs."),
            },
        },
    });
    (document, api.operations)
}

#[test]
fn the_file_is_up_to_date() {
    let document = serde_json::to_string_pretty(&describe().0).unwrap() + "\n";
    if std::env::var_os("WRITE_API").is_some() {
        std::fs::write(FILE, document).unwrap();
        return;
    }
    // Git may write the file with Windows line ends.
    let saved = std::fs::read_to_string(FILE).unwrap_or_default().replace("\r\n", "\n");
    assert!(saved == document, "run: WRITE_API=1 cargo test -p ha-server --test openapi");
}

#[test]
fn every_address_is_described() {
    let mut routes: Vec<(String, String)> = Vec::new();
    let router = include_str!("../src/lib.rs").split("let api = Router::new()").nth(1).unwrap();
    for line in router.lines().skip(1).map(str::trim).take_while(|line| !line.is_empty()) {
        let Some((path, handlers)) = line.strip_prefix(".route(\"").and_then(|line| line.split_once("\", ")) else {
            continue;
        };
        for method in ["get", "post", "put", "patch", "delete"] {
            if handlers.starts_with(&format!("{method}(")) || handlers.contains(&format!(").{method}(")) {
                routes.push((path.into(), method.to_uppercase()));
            }
        }
    }
    let mut described: Vec<(String, String)> =
        describe().1.into_iter().map(|o| (o.path.into(), o.method.to_string())).collect();
    routes.sort();
    described.sort();
    assert_eq!(routes, described);
}

/// Every operation, with every kind of credential.
#[tokio::test]
async fn key_4_only_the_named_credentials_are_let_in() {
    let server = Server::with(|config| {
        config.requests_per_minute = 100_000;
        config.messages_per_minute = 100_000;
    })
    .await;
    let device = server.launch().await;
    let (_, agent) = server.agent(&device, "Builder").await;
    let mut keys: BTreeMap<&str, (String, String)> = BTreeMap::new();
    for scope in SCOPES {
        let others: Vec<_> = SCOPES.iter().filter(|other| *other != scope).collect();
        let mut made = Vec::new();
        for scopes in [json!([scope]), json!(others)] {
            let (status, key) = server.post("/api-keys", &device, json!({"name": "Key", "scopes": scopes})).await;
            assert_eq!(status, StatusCode::CREATED);
            made.push(text(&key["secret"]));
        }
        let without = made.pop().unwrap();
        keys.insert(scope, (made.pop().unwrap(), without));
    }
    let any_key = &keys["chats:read"].0;

    for Operation { method, path, who, example } in describe().1 {
        let path = path.replace("{type}", "agent").replace("{member}", ID);
        let path: String =
            path.split('/').map(|part| if part.starts_with('{') { ID } else { part }).collect::<Vec<_>>().join("/");
        let (with, without) = match who {
            Person(scope) | Member(scope) => (&keys[scope].0, &keys[scope].1),
            _ => (any_key, any_key),
        };
        let person = matches!(who, Person(_) | Member(_));
        for (name, token, expected) in [
            ("no credential", "", who == Public),
            ("a device", &device, who != Agent),
            ("an agent", &agent, matches!(who, Public | Agent | Member(_) | Anyone)),
            ("a key with the scope", with, person || matches!(who, Public | Anyone)),
            ("a key without the scope", without, matches!(who, Public | Anyone)),
        ] {
            let (status, body) = server.call(method.clone(), &path, token, example.clone()).await;
            let refused =
                status == StatusCode::UNAUTHORIZED || (status == StatusCode::FORBIDDEN && code(&body) == "forbidden");
            assert_eq!(!refused, expected, "{method} {path} with {name}: {status} {body}");
        }
    }
}
