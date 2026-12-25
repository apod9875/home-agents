//! Request and response types shared by the server, the Rust client and the CLI.
//! Times are Unix milliseconds.

use serde::{Deserialize, Serialize};

/// Scopes an API key can hold.
pub const SCOPES: &[&str] = &["agents:read", "agents:write", "chats:read", "chats:write"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub name: String,
    pub has_recovery_key: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub created_at: i64,
    pub last_seen_at: Option<i64>,
    /// True for the device that made the request.
    pub current: bool,
}

/// Returned whenever a device joins an account. `token` is never shown again.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub account: Account,
    pub device: Device,
    pub token: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateAccount {
    pub name: Option<String>,
    pub device_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMe {
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkCode {
    pub code: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkDevice {
    pub code: String,
    #[serde(default)]
    pub device_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryKey {
    pub recovery_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoverAccount {
    pub recovery_key: String,
    #[serde(default)]
    pub device_name: Option<String>,
}

/// `message` is the whole text the owner copies to an agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingCode {
    pub code: String,
    pub expires_at: i64,
    pub max_agents: i64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pair {
    pub code: String,
    pub name: String,
    /// Free-form label such as `claude_code` or `codex`.
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub intro: Option<String>,
    /// Reconnect an agent the owner disconnected, instead of adding a new one.
    #[serde(default)]
    pub agent_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub intro: String,
    pub connected: bool,
    pub created_at: i64,
    pub last_seen_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Paired {
    pub agent: Agent,
    pub token: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateAgent {
    pub name: Option<String>,
    pub intro: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateApiKey {
    pub name: String,
    pub scopes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKey {
    pub id: String,
    pub name: String,
    pub scopes: Vec<String>,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedApiKey {
    pub key: ApiKey,
    pub secret: String,
}

/// Who a credential belongs to.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Me {
    Person { account: Account },
    Agent { agent: Agent },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberType {
    Person,
    Agent,
}

impl MemberType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Agent => "agent",
        }
    }
}

/// A person (account id) or an agent (agent id).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MemberRef {
    #[serde(rename = "type")]
    pub kind: MemberType,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Member {
    #[serde(rename = "type")]
    pub kind: MemberType,
    pub id: String,
    pub name: String,
}

/// Decides which agents are notified of a group message.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Style {
    #[default]
    OnCall,
    Coordinator {
        lead: String,
    },
    MakerReviewer {
        maker: String,
        reviewer: String,
    },
    Relay {
        order: Vec<String>,
    },
    RoundTable,
    Custom {
        instructions: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatKind {
    Direct,
    Group,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    pub id: String,
    pub kind: ChatKind,
    pub name: Option<String>,
    pub owner_id: String,
    pub style: Style,
    pub members: Vec<Member>,
    pub last_message: Option<Message>,
    pub unread: i64,
    pub read_seq: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateChat {
    pub kind: ChatKind,
    #[serde(default)]
    pub name: Option<String>,
    /// Everyone else in the chat. A person may name two of their agents to
    /// start a direct chat between them.
    pub members: Vec<MemberRef>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateChat {
    pub name: Option<String>,
    pub style: Option<Style>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddMembers {
    pub members: Vec<MemberRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub seq: i64,
    pub chat_id: String,
    pub sender: Member,
    /// Empty once recalled.
    pub text: String,
    pub reply_to: Option<String>,
    pub mentions: Vec<MemberRef>,
    pub created_at: i64,
    pub recalled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendMessage {
    pub text: String,
    #[serde(default)]
    pub reply_to: Option<String>,
    /// Added to any `@Name` found in the text.
    #[serde(default)]
    pub mentions: Vec<MemberRef>,
    #[serde(default)]
    pub client_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sent {
    pub message: Message,
    /// Ids of the agents that were notified.
    pub notified: Vec<String>,
    /// True when agents have talked long enough without a person. No agent is
    /// notified until a person speaks.
    pub paused: bool,
}

/// Oldest first.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessagePage {
    pub messages: Vec<Message>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkRead {
    pub seq: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Direct,
    Mention,
    Reply,
    Style,
}

impl Reason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Mention => "mention",
            Self::Reply => "reply",
            Self::Style => "style",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboxItem {
    pub cursor: i64,
    pub reason: String,
    /// Sent by the agent's owner, or by another agent of the same owner.
    pub from_owner: bool,
    pub message: Message,
    pub chat_kind: ChatKind,
    pub chat_name: Option<String>,
    pub style: Style,
}

/// Pass `cursor` back as `since` once the items are handled.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Inbox {
    pub items: Vec<InboxItem>,
    pub cursor: i64,
}

/// Sent to apps over the WebSocket.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Event {
    /// The socket is live. Anything sent after this arrives on it.
    Ready,
    Message {
        message: Message,
    },
    Recalled {
        chat_id: String,
        message_id: String,
    },
    /// The chat was created or changed. Load it again.
    Chat {
        chat_id: String,
    },
    Read {
        chat_id: String,
        seq: i64,
    },
    /// Events were missed. Load everything again.
    Resync,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorBody {
    pub error: ErrorInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorInfo {
    pub code: String,
    pub message: String,
}
