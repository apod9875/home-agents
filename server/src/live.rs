//! Live delivery: a WebSocket for apps and a long-poll inbox for agents.

use std::{sync::Arc, time::Duration};

use axum::{
    Json,
    extract::{
        Query, State,
        rejection::QueryRejection,
        ws::{Message as Frame, WebSocket, WebSocketUpgrade, rejection::WebSocketUpgradeRejection},
    },
    http::StatusCode,
    response::Response,
};
use ha_protocol::{Event, Inbox, InboxItem};
use serde::Deserialize;
use tokio::{
    sync::broadcast::{self, error::RecvError},
    time::{Instant, interval, timeout_at},
};

use crate::{
    AppState,
    auth::Principal,
    chats,
    error::{ApiError, ApiResult},
    messages, work,
};

const INBOX_WAIT_MAX_SECS: u64 = 25;
const INBOX_PAGE: i64 = 50;
const PING_EVERY: Duration = Duration::from_secs(30);
const SILENCE_MAX: Duration = Duration::from_secs(75);

enum Signal {
    Event {
        accounts: Vec<String>,
        agents: Vec<String>,
        json: String,
    },
    /// A device or agent whose credential stopped working.
    Revoked(String),
}

/// Carries events from requests to open sockets and waiting inboxes.
#[derive(Clone)]
pub struct Bus(broadcast::Sender<Arc<Signal>>);

impl Bus {
    pub fn new() -> Self {
        Self(broadcast::channel(1024).0)
    }

    pub fn event(&self, accounts: Vec<String>, agents: Vec<String>, event: &Event) {
        match serde_json::to_string(event) {
            // Sending fails only when nobody is listening.
            Ok(json) => drop(self.0.send(Arc::new(Signal::Event { accounts, agents, json }))),
            Err(error) => tracing::error!(%error, "event could not be written"),
        }
    }

    pub fn revoked(&self, id: &str) {
        drop(self.0.send(Arc::new(Signal::Revoked(id.to_owned()))));
    }
}

pub async fn socket(
    State(state): State<AppState>,
    who: Principal,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> ApiResult<Response> {
    let (account_id, device_id) = who.owner_device()?;
    let (account_id, device_id) = (account_id.to_owned(), device_id.to_owned());
    let upgrade =
        upgrade.map_err(|rejection| ApiError::new(rejection.status(), "bad_request", rejection.body_text()))?;
    // Listen first, then check the device again, so a removal in between isn't missed.
    let signals = state.bus.0.subscribe();
    let still_linked: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM devices WHERE id = ?)")
        .bind(&device_id)
        .fetch_one(&state.db)
        .await?;
    if !still_linked {
        return Err(ApiError::unauthorized());
    }
    Ok(upgrade.max_message_size(4096).on_upgrade(move |socket| async move {
        // An error here only means the app went away.
        drop(run_socket(socket, signals, &account_id, &device_id).await);
    }))
}

async fn run_socket(
    mut socket: WebSocket,
    mut signals: broadcast::Receiver<Arc<Signal>>,
    account_id: &str,
    device_id: &str,
) -> Result<(), axum::Error> {
    let frame = |event: &Event| serde_json::to_string(event).map(Frame::from).map_err(axum::Error::new);
    socket.send(frame(&Event::Ready)?).await?;
    let mut ping = interval(PING_EVERY);
    let mut last_heard = Instant::now();
    loop {
        tokio::select! {
            signal = signals.recv() => match signal {
                Ok(signal) => match &*signal {
                    Signal::Event { accounts, json, .. } if accounts.iter().any(|id| id == account_id) => {
                        socket.send(Frame::from(json.clone())).await?;
                    }
                    Signal::Revoked(id) if id == device_id => return socket.send(Frame::Close(None)).await,
                    _ => {}
                },
                Err(RecvError::Lagged(_)) => socket.send(frame(&Event::Resync)?).await?,
                Err(RecvError::Closed) => return Ok(()),
            },
            incoming = socket.recv() => match incoming {
                Some(Ok(Frame::Close(_))) | None => return Ok(()),
                Some(Ok(_)) => last_heard = Instant::now(),
                Some(Err(error)) => return Err(error),
            },
            _ = ping.tick() => {
                if last_heard.elapsed() > SILENCE_MAX {
                    return Ok(());
                }
                socket.send(Frame::Ping(axum::body::Bytes::new())).await?;
            }
        }
    }
}

#[derive(Deserialize)]
pub struct InboxQuery {
    since: Option<i64>,
    wait: Option<u64>,
}

/// Messages this agent was notified of. Passing `since` confirms everything up to
/// that cursor. Without it, the inbox continues from the last confirmed cursor.
pub async fn inbox(
    State(state): State<AppState>,
    who: Principal,
    query: Result<Query<InboxQuery>, QueryRejection>,
) -> ApiResult<Json<Inbox>> {
    let Principal::Agent { agent_id } = &who else {
        return Err(ApiError::new(StatusCode::FORBIDDEN, "forbidden", "Only agents have an inbox."));
    };
    let Query(query) = query.map_err(|rejection| ApiError::bad_request(rejection.body_text()))?;
    let deadline = Instant::now() + Duration::from_secs(query.wait.unwrap_or(0).min(INBOX_WAIT_MAX_SECS));
    let mut signals = state.bus.0.subscribe();

    if let Some(since) = query.since {
        // Never past the newest delivery, or a wrong number would hide later ones.
        sqlx::query(
            "UPDATE agents SET inbox_cursor = MAX(inbox_cursor, \
             MIN(?1, (SELECT COALESCE(MAX(seq), 0) FROM deliveries WHERE agent_id = ?2))) WHERE id = ?2",
        )
        .bind(since)
        .bind(agent_id)
        .execute(&state.db)
        .await?;
    }
    let saved: i64 =
        sqlx::query_scalar("SELECT inbox_cursor FROM agents WHERE id = ?").bind(agent_id).fetch_one(&state.db).await?;
    let start = query.since.map_or(saved, |since| since.clamp(0, saved));

    loop {
        let items = pending(&state, agent_id, start).await?;
        if !items.is_empty() || Instant::now() >= deadline {
            let cursor = items.last().map_or(start, |item| item.cursor);
            work::received(&state, agent_id, start, cursor).await?;
            return Ok(Json(Inbox { items, cursor }));
        }
        loop {
            match timeout_at(deadline, signals.recv()).await {
                Err(_) | Ok(Err(RecvError::Closed)) => return Ok(Json(Inbox { items, cursor: start })),
                Ok(Err(RecvError::Lagged(_))) => break,
                Ok(Ok(signal)) => match &*signal {
                    Signal::Event { agents, .. } if agents.contains(agent_id) => break,
                    Signal::Revoked(id) if id == agent_id => return Err(ApiError::unauthorized()),
                    _ => {}
                },
            }
        }
    }
}

#[derive(sqlx::FromRow)]
struct DeliveryRow {
    cursor: i64,
    message_seq: i64,
    reason: String,
    kind: String,
    chat_name: Option<String>,
    style: String,
    from_owner: bool,
}

async fn pending(state: &AppState, agent_id: &str, after: i64) -> ApiResult<Vec<InboxItem>> {
    let mut db = state.db.acquire().await?;
    let rows: Vec<DeliveryRow> = sqlx::query_as(
        "SELECT d.seq AS cursor, d.message_seq, d.reason, c.kind, c.name AS chat_name, c.style, \
           me.account_id = COALESCE(other.account_id, m.sender_id) AS from_owner FROM deliveries d \
         JOIN agents me ON me.id = d.agent_id \
         JOIN messages m ON m.seq = d.message_seq JOIN chats c ON c.id = m.chat_id \
         LEFT JOIN agents other ON m.sender_type = 'agent' AND other.id = m.sender_id \
         WHERE d.agent_id = ? AND d.seq > ? ORDER BY d.seq LIMIT ?",
    )
    .bind(agent_id)
    .bind(after)
    .bind(INBOX_PAGE)
    .fetch_all(&mut *db)
    .await?;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(InboxItem {
            cursor: row.cursor,
            reason: row.reason,
            from_owner: row.from_owner,
            message: messages::by_seq(&mut db, row.message_seq).await?,
            chat_kind: chats::chat_kind(&row.kind),
            chat_name: row.chat_name,
            style: chats::parse_style(&row.style)?,
        });
    }
    Ok(items)
}
