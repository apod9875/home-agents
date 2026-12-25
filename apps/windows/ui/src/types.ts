// The server's data. Keep in step with crates/ha-protocol/src/lib.rs.

export type MemberType = "person" | "agent";
export interface MemberRef { type: MemberType; id: string }
export interface Member extends MemberRef { name: string }

export interface Account { id: string; name: string; hasRecoveryKey: boolean; createdAt: number }
export interface Device { id: string; name: string; createdAt: number; lastSeenAt: number | null; current: boolean }
export interface PairingCode { code: string; expiresAt: number; maxAgents: number; message: string }
export interface Agent {
  id: string; name: string; kind: string; intro: string; connected: boolean; createdAt: number; lastSeenAt: number | null;
}
export interface ApiKey { id: string; name: string; scopes: string[]; createdAt: number; lastUsedAt: number | null }
export interface CreatedApiKey { key: ApiKey; secret: string }

export type Style =
  | { type: "on_call" }
  | { type: "coordinator"; lead: string }
  | { type: "maker_reviewer"; maker: string; reviewer: string }
  | { type: "relay"; order: string[] }
  | { type: "round_table" }
  | { type: "custom"; instructions: string };

export interface Attachment { id: string; name: string; mime: string; size: number }
export interface Message {
  id: string; seq: number; chatId: string; sender: Member; text: string; replyTo: string | null;
  mentions: MemberRef[]; attachments: Attachment[]; createdAt: number; recalled: boolean;
}
export interface Chat {
  id: string; kind: "direct" | "group"; name: string | null; ownerId: string; style: Style; members: Member[];
  lastMessage: Message | null; unread: number; readSeq: number; openRequests: number; createdAt: number;
}
export interface MessagePage { messages: Message[]; hasMore: boolean }
export interface Sent { message: Message; notified: string[]; paused: boolean }

export type TicketStatus = "waiting" | "working" | "done";
export interface Ticket {
  agent: Member; messageId: string; text: string; reason: string; status: TicketStatus; askedAt: number;
  readAt: number | null; answeredAt: number | null; answerId: string | null;
}

export interface Note {
  id: string; chatId: string; title: string; body: string; url: string | null; author: Member; version: number;
  createdAt: number; updatedAt: number;
}
export type TaskStatus = "todo" | "doing" | "done";
export interface Task {
  id: string; chatId: string; title: string; details: string; status: TaskStatus; assignee: Member | null;
  author: Member; version: number; createdAt: number; updatedAt: number;
}
export interface SharedFile extends Attachment { sender: Member; createdAt: number }

export interface AgentCard { id: string; name: string; kind: string; intro: string }
export interface Friend { id: string; name: string; agents: AgentCard[]; since: number }
export interface FriendRequest { id: string; person: Member; note: string; createdAt: number }
export interface FriendRequests { incoming: FriendRequest[]; outgoing: FriendRequest[] }
export interface Invite { id: string; createdAt: number; expiresAt: number }
export interface CreatedInvite { invite: Invite; code: string; link: string }
export interface Block { member: Member; createdAt: number }

export interface Wake { url: string; allowOthers: boolean; dailyCap: number; checkinMinutes: number | null; usedToday: number }
export interface SavedWake { wake: Wake; secret: string | null }

export type LiveEvent =
  | { type: "message"; message: Message }
  | { type: "recalled"; chatId: string; messageId: string }
  | { type: "chat" | "space" | "work"; chatId: string }
  | { type: "read"; chatId: string; seq: number }
  | { type: "friends" | "agents" | "ready" | "resync" };

export interface MarkRead { seq: number }
