CREATE TABLE chats (
    id         TEXT PRIMARY KEY,
    kind       TEXT NOT NULL CHECK (kind IN ('direct', 'group')),
    name       TEXT,
    owner_id   TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    -- The two members of a direct chat, sorted, so each pair has one chat.
    direct_key TEXT UNIQUE,
    style      TEXT NOT NULL,
    created_at INTEGER NOT NULL
) STRICT;

-- member_id is an account id for a person and an agent id for an agent.
CREATE TABLE members (
    chat_id     TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    member_type TEXT NOT NULL CHECK (member_type IN ('person', 'agent')),
    member_id   TEXT NOT NULL,
    joined_at   INTEGER NOT NULL,
    PRIMARY KEY (chat_id, member_type, member_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX members_member ON members(member_type, member_id);

-- seq orders every message on the server and doubles as the paging cursor.
CREATE TABLE messages (
    seq         INTEGER PRIMARY KEY AUTOINCREMENT,
    id          TEXT NOT NULL UNIQUE,
    chat_id     TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    sender_type TEXT NOT NULL,
    sender_id   TEXT NOT NULL,
    text        TEXT NOT NULL,
    reply_to    TEXT,
    mentions    TEXT NOT NULL,
    -- Chosen by the sender, so a retried send is stored once.
    client_id   TEXT,
    created_at  INTEGER NOT NULL,
    recalled_at INTEGER,
    UNIQUE (sender_type, sender_id, client_id)
) STRICT;
CREATE INDEX messages_chat ON messages(chat_id, seq);

CREATE TABLE reads (
    chat_id     TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    member_type TEXT NOT NULL,
    member_id   TEXT NOT NULL,
    seq         INTEGER NOT NULL,
    PRIMARY KEY (chat_id, member_type, member_id)
) STRICT, WITHOUT ROWID;

-- An agent's inbox: the messages it was notified of. seq is the inbox cursor.
CREATE TABLE deliveries (
    seq         INTEGER PRIMARY KEY AUTOINCREMENT,
    agent_id    TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    message_seq INTEGER NOT NULL REFERENCES messages(seq) ON DELETE CASCADE,
    reason      TEXT NOT NULL,
    UNIQUE (agent_id, message_seq)
) STRICT;
CREATE INDEX deliveries_agent ON deliveries(agent_id, seq);

ALTER TABLE agents ADD COLUMN inbox_cursor INTEGER NOT NULL DEFAULT 0;
