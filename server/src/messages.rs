//! Sending, reading and recalling messages.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use ha_protocol::{Event, MarkRead, Member, MemberRef, MemberType, Message, MessagePage, SendMessage, Sent};
use serde::Deserialize;
use sqlx::SqliteConnection;

use crate::{
    AppState,
    auth::Principal,
    chats, clean_text,
    error::{ApiError, ApiResult, Body},
    friends, new_id, now_ms, styles, uploads, wake,
};

const TEXT_MAX: usize = 10_000;
const RECALL_MS: i64 = 2 * 60 * 1000;
const PAGE_MAX: i64 = 100;

/// Every message query selects the same columns, in the order of `MessageRow`.
macro_rules! select_messages {
    ($rest:literal) => {
        concat!(
            "SELECT m.seq, m.id, m.chat_id, m.sender_type, m.sender_id, COALESCE(a.name, p.name, '') AS sender_name, ",
            "m.text, m.reply_to, m.mentions, m.created_at, m.recalled_at IS NOT NULL AS recalled, ",
            "(SELECT json_group_array(json_object('id', u.id, 'name', u.name, 'mime', u.mime, 'size', u.size) ",
            "ORDER BY u.position) FROM uploads u WHERE u.message_seq = m.seq) AS attachments FROM messages m ",
            "LEFT JOIN agents a ON m.sender_type = 'agent' AND a.id = m.sender_id ",
            "LEFT JOIN accounts p ON m.sender_type = 'person' AND p.id = m.sender_id ",
            $rest
        )
    };
}

#[derive(sqlx::FromRow)]
struct MessageRow {
    seq: i64,
    id: String,
    chat_id: String,
    sender_type: String,
    sender_id: String,
    sender_name: String,
    text: String,
    reply_to: Option<String>,
    mentions: String,
    attachments: String,
    created_at: i64,
    recalled: bool,
}

impl TryFrom<MessageRow> for Message {
    type Error = ApiError;

    fn try_from(row: MessageRow) -> ApiResult<Self> {
        Ok(Self {
            id: row.id,
            seq: row.seq,
            chat_id: row.chat_id,
            sender: Member { kind: chats::member_type(&row.sender_type), id: row.sender_id, name: row.sender_name },
            text: row.text,
            reply_to: row.reply_to,
            mentions: serde_json::from_str(&row.mentions).map_err(|error| ApiError::internal(&error))?,
            attachments: serde_json::from_str(&row.attachments).map_err(|error| ApiError::internal(&error))?,
            created_at: row.created_at,
            recalled: row.recalled,
        })
    }
}

pub async fn last(db: &mut SqliteConnection, chat_id: &str) -> ApiResult<Option<Message>> {
    let row: Option<MessageRow> = sqlx::query_as(select_messages!("WHERE m.chat_id = ? ORDER BY m.seq DESC LIMIT 1"))
        .bind(chat_id)
        .fetch_optional(db)
        .await?;
    row.map(Message::try_from).transpose()
}

pub async fn by_seq(db: &mut SqliteConnection, seq: i64) -> ApiResult<Message> {
    let row: MessageRow = sqlx::query_as(select_messages!("WHERE m.seq = ?")).bind(seq).fetch_one(db).await?;
    row.try_into()
}

pub async fn by_id(db: &mut SqliteConnection, id: &str) -> ApiResult<Message> {
    let row: Option<MessageRow> =
        sqlx::query_as(select_messages!("WHERE m.id = ?")).bind(id).fetch_optional(db).await?;
    row.ok_or_else(|| ApiError::not_found("Message"))?.try_into()
}

pub async fn send(
    State(state): State<AppState>,
    who: Principal,
    Path(chat_id): Path<String>,
    Body(input): Body<SendMessage>,
) -> ApiResult<(StatusCode, Json<Sent>)> {
    let me = who.member("chats:write")?;
    let text = clean_text(&input.text, TEXT_MAX, "A message")?;
    if text.is_empty() && input.attachments.is_empty() {
        return Err(ApiError::bad_request("Write something first."));
    }
    if input.attachments.len() > uploads::PER_MESSAGE_MAX {
        return Err(ApiError::bad_request(format!(
            "A message can have at most {} attachments.",
            uploads::PER_MESSAGE_MAX
        )));
    }
    if input.client_id.as_ref().is_some_and(|id| id.is_empty() || id.len() > 100) {
        return Err(ApiError::bad_request("clientId needs 1 to 100 characters."));
    }

    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    chats::require_access(&mut tx, &chat_id, &me).await?;

    // A retry of a send that already worked returns the first result.
    if let Some(client_id) = &input.client_id {
        let earlier: Option<(i64, String)> = sqlx::query_as(
            "SELECT seq, chat_id FROM messages WHERE sender_type = ? AND sender_id = ? AND client_id = ?",
        )
        .bind(me.kind.as_str())
        .bind(&me.id)
        .bind(client_id)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((seq, earlier_chat)) = earlier {
            if earlier_chat != chat_id {
                return Err(ApiError::bad_request("That clientId was used in another chat."));
            }
            let notified = sqlx::query_scalar("SELECT agent_id FROM deliveries WHERE message_seq = ? ORDER BY seq")
                .bind(seq)
                .fetch_all(&mut *tx)
                .await?;
            let message = by_seq(&mut tx, seq).await?;
            return Ok((StatusCode::OK, Json(Sent { message, notified, paused: false })));
        }
    }
    state.message_limit.check(&format!("{}:{chat_id}", me.id))?;

    let replied_to = match &input.reply_to {
        Some(id) => {
            let original = by_id(&mut tx, id).await?;
            if original.chat_id != chat_id {
                return Err(ApiError::not_found("Message"));
            }
            Some(MemberRef { kind: original.sender.kind, id: original.sender.id })
        }
        None => None,
    };

    let members = chats::members(&mut tx, &chat_id).await?;
    let people: Vec<&Member> = members.iter().filter(|m| m.kind == MemberType::Person).collect();
    if let [a, b] = people.as_slice() {
        let direct: bool = sqlx::query_scalar("SELECT kind = 'direct' FROM chats WHERE id = ?")
            .bind(&chat_id)
            .fetch_one(&mut *tx)
            .await?;
        if direct && !friends::are_friends(&mut tx, &a.id, &b.id).await? {
            return Err(ApiError::new(StatusCode::FORBIDDEN, "not_friends", "You are no longer friends."));
        }
    }
    let mut mentions = styles::find_mentions(&text, &members);
    for mention in input.mentions {
        if !members.iter().any(|m| m.kind == mention.kind && m.id == mention.id) {
            return Err(ApiError::bad_request("Only members of the chat can be mentioned."));
        }
        if !mentions.contains(&mention) {
            mentions.push(mention);
        }
    }

    let seq = sqlx::query(
        "INSERT INTO messages (id, chat_id, sender_type, sender_id, text, reply_to, mentions, client_id, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(new_id())
    .bind(&chat_id)
    .bind(me.kind.as_str())
    .bind(&me.id)
    .bind(&text)
    .bind(&input.reply_to)
    .bind(serde_json::to_string(&mentions).map_err(|error| ApiError::internal(&error))?)
    .bind(&input.client_id)
    .bind(now_ms())
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    uploads::share(&mut tx, &me, &chat_id, Some(seq), &input.attachments).await?;

    let agent_turns: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM messages WHERE chat_id = ?1 AND sender_type = 'agent' AND seq > \
         COALESCE((SELECT MAX(seq) FROM messages WHERE chat_id = ?1 AND sender_type = 'person'), 0)",
    )
    .bind(&chat_id)
    .fetch_one(&mut *tx)
    .await?;
    let paused = agent_turns >= state.max_agent_turns;

    let mut notified = Vec::new();
    if !paused {
        let (kind, style): (String, String) =
            sqlx::query_as("SELECT kind, style FROM chats WHERE id = ?").bind(&chat_id).fetch_one(&mut *tx).await?;
        let agents: Vec<String> = sqlx::query_scalar(
            "SELECT a.id FROM members m JOIN agents a ON a.id = m.member_id \
             WHERE m.chat_id = ? AND m.member_type = 'agent' AND a.removed_at IS NULL ORDER BY m.joined_at, a.id",
        )
        .bind(&chat_id)
        .fetch_all(&mut *tx)
        .await?;
        let turn = styles::Turn {
            sender: &me,
            mentions: &mentions,
            replied_to: replied_to.as_ref(),
            agents: &agents,
            direct: kind == "direct",
        };
        for (agent_id, reason) in styles::notify(&chats::parse_style(&style)?, &turn) {
            if friends::agent_ignores(&mut tx, &agent_id, &me).await? {
                continue;
            }
            sqlx::query("INSERT INTO deliveries (agent_id, message_seq, reason) VALUES (?, ?, ?)")
                .bind(&agent_id)
                .bind(seq)
                .bind(reason.as_str())
                .execute(&mut *tx)
                .await?;
            notified.push((agent_id, reason));
        }
    }
    save_read(&mut tx, &chat_id, &me, seq).await?;

    let message = by_seq(&mut tx, seq).await?;
    let people = chats::audience(&mut tx, &chat_id).await?;
    tx.commit().await?;
    // The message is saved, so a problem with a webhook must not look like a failed send.
    drop(wake::message(&state, &notified, &message).await);
    let notified: Vec<String> = notified.into_iter().map(|(id, _)| id).collect();
    state.bus.event(people, notified.clone(), &Event::Message { message: message.clone() });
    Ok((StatusCode::CREATED, Json(Sent { message, notified, paused })))
}

#[derive(Deserialize)]
pub struct Page {
    before: Option<i64>,
    after: Option<i64>,
    limit: Option<i64>,
}

/// The newest messages, those before a point, or, to catch up, those after one.
pub async fn history(
    State(state): State<AppState>,
    who: Principal,
    Path(chat_id): Path<String>,
    page: Result<Query<Page>, axum::extract::rejection::QueryRejection>,
) -> ApiResult<Json<MessagePage>> {
    let me = who.member("chats:read")?;
    let Query(page) = page.map_err(|rejection| ApiError::bad_request(rejection.body_text()))?;
    if page.before.is_some() && page.after.is_some() {
        return Err(ApiError::bad_request("Use before or after, not both."));
    }
    let limit = page.limit.unwrap_or(50).clamp(1, PAGE_MAX);
    let mut db = state.db.acquire().await?;
    chats::require_access(&mut db, &chat_id, &me).await?;

    // One extra row shows whether there is more.
    let mut rows: Vec<MessageRow> = if let Some(after) = page.after {
        sqlx::query_as(select_messages!("WHERE m.chat_id = ? AND m.seq > ? ORDER BY m.seq LIMIT ?"))
            .bind(&chat_id)
            .bind(after)
            .bind(limit + 1)
            .fetch_all(&mut *db)
            .await?
    } else {
        sqlx::query_as(select_messages!("WHERE m.chat_id = ? AND m.seq < ? ORDER BY m.seq DESC LIMIT ?"))
            .bind(&chat_id)
            .bind(page.before.unwrap_or(i64::MAX))
            .bind(limit + 1)
            .fetch_all(&mut *db)
            .await?
    };
    let has_more = i64::try_from(rows.len()).is_ok_and(|count| count > limit);
    if has_more {
        rows.pop();
    }
    if page.after.is_none() {
        rows.reverse();
    }
    let messages = rows.into_iter().map(Message::try_from).collect::<ApiResult<_>>()?;
    Ok(Json(MessagePage { messages, has_more }))
}

pub async fn recall(State(state): State<AppState>, who: Principal, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let me = who.member("chats:write")?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    let message = by_id(&mut tx, &id).await?;
    chats::require_access(&mut tx, &message.chat_id, &me)
        .await
        .map_err(|error| if error.code == "not_found" { ApiError::not_found("Message") } else { error })?;
    if message.sender.kind != me.kind || message.sender.id != me.id {
        return Err(ApiError::forbidden("You can only recall your own messages."));
    }
    if message.recalled {
        return Ok(StatusCode::NO_CONTENT);
    }
    if now_ms() - message.created_at > RECALL_MS {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "too_late",
            "Messages can be recalled for 2 minutes after sending.",
        ));
    }
    sqlx::query("UPDATE messages SET text = '', mentions = '[]', recalled_at = ? WHERE seq = ?")
        .bind(now_ms())
        .bind(message.seq)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM deliveries WHERE message_seq = ?").bind(message.seq).execute(&mut *tx).await?;
    let files: Vec<String> = sqlx::query_scalar("DELETE FROM uploads WHERE message_seq = ? RETURNING id")
        .bind(message.seq)
        .fetch_all(&mut *tx)
        .await?;
    let people = chats::audience(&mut tx, &message.chat_id).await?;
    tx.commit().await?;
    uploads::remove_bytes(&state, &files).await;
    state.bus.event(people, vec![], &Event::Recalled { chat_id: message.chat_id, message_id: id });
    Ok(StatusCode::NO_CONTENT)
}

/// Read positions only move forward and never past the last message.
async fn save_read(db: &mut SqliteConnection, chat_id: &str, who: &MemberRef, seq: i64) -> ApiResult<i64> {
    Ok(sqlx::query_scalar(
        "INSERT INTO reads (chat_id, member_type, member_id, seq) \
         VALUES (?1, ?2, ?3, MIN(?4, (SELECT COALESCE(MAX(seq), 0) FROM messages WHERE chat_id = ?1))) \
         ON CONFLICT DO UPDATE SET seq = MAX(seq, excluded.seq) RETURNING seq",
    )
    .bind(chat_id)
    .bind(who.kind.as_str())
    .bind(&who.id)
    .bind(seq.max(0))
    .fetch_one(db)
    .await?)
}

pub async fn mark_read(
    State(state): State<AppState>,
    who: Principal,
    Path(chat_id): Path<String>,
    Body(input): Body<MarkRead>,
) -> ApiResult<Json<MarkRead>> {
    let me = who.member("chats:write")?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    chats::require_access(&mut tx, &chat_id, &me).await?;
    let seq = save_read(&mut tx, &chat_id, &me, input.seq).await?;
    tx.commit().await?;
    // Clears the badge on the person's other devices.
    if me.kind == MemberType::Person {
        state.bus.event(vec![me.id], vec![], &Event::Read { chat_id, seq });
    }
    Ok(Json(MarkRead { seq }))
}
