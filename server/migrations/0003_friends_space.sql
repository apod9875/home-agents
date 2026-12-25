-- Two rows per friendship, one for each side.
CREATE TABLE friends (
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    friend_id  TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (account_id, friend_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE friend_requests (
    id         TEXT PRIMARY KEY,
    from_id    TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    to_id      TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    note       TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (from_id, to_id)
) STRICT;
CREATE INDEX friend_requests_to ON friend_requests(to_id);

CREATE TABLE invites (
    id         TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    code_hash  TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
) STRICT;
CREATE INDEX invites_account ON invites(account_id);

CREATE TABLE blocks (
    account_id  TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    target_type TEXT NOT NULL CHECK (target_type IN ('person', 'agent')),
    target_id   TEXT NOT NULL,
    created_at  INTEGER NOT NULL,
    PRIMARY KEY (account_id, target_type, target_id)
) STRICT, WITHOUT ROWID;

-- Read by whoever runs the server, with `ha-server reports`.
CREATE TABLE reports (
    id          TEXT PRIMARY KEY,
    reporter_id TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id   TEXT NOT NULL,
    message_id  TEXT,
    -- Kept with the report, in case the message is recalled later.
    message     TEXT,
    reason      TEXT NOT NULL,
    created_at  INTEGER NOT NULL
) STRICT;

-- version goes up with every change, so two people can't overwrite each other.
CREATE TABLE notes (
    id          TEXT PRIMARY KEY,
    chat_id     TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    title       TEXT NOT NULL,
    body        TEXT NOT NULL,
    url         TEXT,
    author_type TEXT NOT NULL,
    author_id   TEXT NOT NULL,
    version     INTEGER NOT NULL DEFAULT 1,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
) STRICT;
CREATE INDEX notes_chat ON notes(chat_id);

CREATE TABLE tasks (
    id            TEXT PRIMARY KEY,
    chat_id       TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    title         TEXT NOT NULL,
    details       TEXT NOT NULL,
    status        TEXT NOT NULL CHECK (status IN ('todo', 'doing', 'done')),
    assignee_type TEXT,
    assignee_id   TEXT,
    author_type   TEXT NOT NULL,
    author_id     TEXT NOT NULL,
    version       INTEGER NOT NULL DEFAULT 1,
    created_at    INTEGER NOT NULL,
    updated_at    INTEGER NOT NULL
) STRICT;
CREATE INDEX tasks_chat ON tasks(chat_id);
