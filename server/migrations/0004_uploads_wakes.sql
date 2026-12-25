-- The bytes are in the files folder, named by id. An upload without a chat is not
-- shared yet, and is deleted after a day.
CREATE TABLE uploads (
    id          TEXT PRIMARY KEY,
    account_id  TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    owner_type  TEXT NOT NULL,
    owner_id    TEXT NOT NULL,
    chat_id     TEXT REFERENCES chats(id) ON DELETE CASCADE,
    message_seq INTEGER REFERENCES messages(seq) ON DELETE CASCADE,
    position    INTEGER NOT NULL DEFAULT 0,
    name        TEXT NOT NULL,
    mime        TEXT NOT NULL,
    size        INTEGER NOT NULL,
    created_at  INTEGER NOT NULL
) STRICT;
CREATE INDEX uploads_account ON uploads(account_id);
CREATE INDEX uploads_chat ON uploads(chat_id);
CREATE INDEX uploads_message ON uploads(message_seq);

-- The secret signs requests, so it can't be stored as a hash.
CREATE TABLE wakes (
    agent_id        TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
    url             TEXT NOT NULL,
    secret          TEXT NOT NULL,
    allow_others    INTEGER NOT NULL,
    daily_cap       INTEGER NOT NULL,
    checkin_minutes INTEGER,
    checked_in_at   INTEGER NOT NULL
) STRICT;

CREATE TABLE wake_counts (
    agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    day      INTEGER NOT NULL,
    count    INTEGER NOT NULL,
    PRIMARY KEY (agent_id, day)
) STRICT, WITHOUT ROWID;
