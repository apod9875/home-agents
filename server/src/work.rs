//! Who has the work: which agent was asked, which one has read the request, and
//! which one has answered.

use axum::{
    Json,
    extract::{Path, State},
};
use ha_protocol::{Event, Member, MemberType, Ticket, TicketStatus};
use sqlx::SqliteConnection;

use crate::{AppState, auth::Principal, chats, error::ApiResult, now_ms};

/// An agent may decide not to answer, so an old request stops counting as open.
const OPEN_FOR_MS: i64 = 24 * 60 * 60 * 1000;
const EXCERPT_CHARS: i64 = 140;

/// The newest request of each agent in a chat. An answered one stays until a person
/// starts the next round. `?1` is the chat and `?2` the oldest time that still counts.
macro_rules! tickets {
    ($columns:literal) => {
        concat!(
            "WITH asked AS ( \
               SELECT d.seq, d.agent_id, d.reason, d.read_at, m.seq AS message_seq, m.id AS message_id, \
                 m.text, m.created_at, ROW_NUMBER() OVER (PARTITION BY d.agent_id ORDER BY d.seq DESC) AS newest \
               FROM messages m JOIN deliveries d ON d.message_seq = m.seq \
               WHERE m.chat_id = ?1 AND m.created_at > ?2), \
             tickets AS ( \
               SELECT asked.*, (SELECT MIN(r.seq) FROM messages r WHERE r.chat_id = ?1 AND r.sender_type = 'agent' \
                 AND r.sender_id = asked.agent_id AND r.seq > asked.message_seq) AS answer_seq \
               FROM asked JOIN members mem ON mem.chat_id = ?1 AND mem.member_type = 'agent' \
                 AND mem.member_id = asked.agent_id \
               WHERE newest = 1) ",
            $columns
        )
    };
}

#[derive(sqlx::FromRow)]
struct TicketRow {
    agent_id: String,
    agent_name: String,
    message_id: String,
    text: String,
    reason: String,
    created_at: i64,
    read_at: Option<i64>,
    answer_id: Option<String>,
    answered_at: Option<i64>,
}

impl From<TicketRow> for Ticket {
    fn from(row: TicketRow) -> Self {
        let status = match (row.answered_at, row.read_at) {
            (Some(_), _) => TicketStatus::Done,
            (None, Some(_)) => TicketStatus::Working,
            (None, None) => TicketStatus::Waiting,
        };
        Self {
            agent: Member { kind: MemberType::Agent, id: row.agent_id, name: row.agent_name },
            message_id: row.message_id,
            text: row.text,
            reason: row.reason,
            status,
            asked_at: row.created_at,
            read_at: row.read_at,
            answered_at: row.answered_at,
            answer_id: row.answer_id,
        }
    }
}

pub async fn list(
    State(state): State<AppState>,
    who: Principal,
    Path(chat_id): Path<String>,
) -> ApiResult<Json<Vec<Ticket>>> {
    let me = who.member("chats:read")?;
    let mut db = state.db.acquire().await?;
    chats::require_access(&mut db, &chat_id, &me).await?;
    let rows: Vec<TicketRow> = sqlx::query_as(tickets!(
        "SELECT t.agent_id, a.name AS agent_name, t.message_id, SUBSTR(t.text, 1, ?3) AS text, t.reason, \
           t.created_at, t.read_at, answer.id AS answer_id, answer.created_at AS answered_at \
         FROM tickets t JOIN agents a ON a.id = t.agent_id LEFT JOIN messages answer ON answer.seq = t.answer_seq \
         WHERE t.answer_seq IS NULL OR t.message_seq >= COALESCE( \
           (SELECT MAX(seq) FROM messages WHERE chat_id = ?1 AND sender_type = 'person'), 0) \
         ORDER BY t.seq"
    ))
    .bind(&chat_id)
    .bind(now_ms() - OPEN_FOR_MS)
    .bind(EXCERPT_CHARS)
    .fetch_all(&mut *db)
    .await?;
    Ok(Json(rows.into_iter().map(Ticket::from).collect()))
}

/// How many agents still have a request to answer.
pub async fn open(db: &mut SqliteConnection, chat_id: &str) -> ApiResult<i64> {
    Ok(sqlx::query_scalar(tickets!("SELECT COUNT(*) FROM tickets WHERE answer_seq IS NULL"))
        .bind(chat_id)
        .bind(now_ms() - OPEN_FOR_MS)
        .fetch_one(db)
        .await?)
}

/// The agent has just received everything after `start` up to `cursor`.
pub async fn received(state: &AppState, agent_id: &str, start: i64, cursor: i64) -> ApiResult<()> {
    let messages: Vec<i64> = sqlx::query_scalar(
        "UPDATE deliveries SET read_at = ? WHERE agent_id = ? AND seq > ? AND seq <= ? AND read_at IS NULL \
         RETURNING message_seq",
    )
    .bind(now_ms())
    .bind(agent_id)
    .bind(start)
    .bind(cursor)
    .fetch_all(&state.db)
    .await?;
    let mut told: Vec<String> = Vec::new();
    let mut db = state.db.acquire().await?;
    for seq in messages {
        let chat_id: String =
            sqlx::query_scalar("SELECT chat_id FROM messages WHERE seq = ?").bind(seq).fetch_one(&mut *db).await?;
        if !told.contains(&chat_id) {
            let people = chats::audience(&mut db, &chat_id).await?;
            state.bus.event(people, vec![], &Event::Work { chat_id: chat_id.clone() });
            told.push(chat_id);
        }
    }
    Ok(())
}
