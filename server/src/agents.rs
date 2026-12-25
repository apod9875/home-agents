//! Pairing codes and the owner's agents.

use std::net::SocketAddr;

use axum::{
    Json,
    extract::{ConnectInfo, Path, State},
    http::StatusCode,
};
use ha_protocol::{Agent, Event, Pair, Paired, PairingCode, UpdateAgent};
use sqlx::SqliteConnection;

use crate::{
    AppState,
    auth::Principal,
    chats, clean_name, clean_text,
    error::{ApiError, ApiResult, Body},
    new_id, now_ms, secret,
};

const PAIRING_CODE_MS: i64 = 24 * 60 * 60 * 1000;
const AGENTS_PER_CODE: i64 = 10;
const INTRO_MAX: usize = 300;
const LABELS: usize = 8;

/// The label colour every app gives an agent. It depends only on the id, so it never changes.
fn label(id: &str) -> usize {
    id.bytes().fold(0u32, |hash, byte| hash.wrapping_mul(31).wrapping_add(byte.into())) as usize % LABELS
}

/// A new id whose colour is the one this person's agents use least.
async fn new_agent_id(tx: &mut SqliteConnection, account_id: &str) -> sqlx::Result<String> {
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM agents WHERE account_id = ? AND removed_at IS NULL")
        .bind(account_id)
        .fetch_all(tx)
        .await?;
    let mut used = [0; LABELS];
    ids.iter().for_each(|id| used[label(id)] += 1);
    loop {
        let id = new_id();
        if used.iter().all(|&count| count >= used[label(&id)]) {
            return Ok(id);
        }
    }
}

#[derive(sqlx::FromRow)]
struct AgentRow {
    id: String,
    name: String,
    kind: String,
    intro: String,
    connected: bool,
    created_at: i64,
    last_seen_at: Option<i64>,
}

impl From<AgentRow> for Agent {
    fn from(row: AgentRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            kind: row.kind,
            intro: row.intro,
            connected: row.connected,
            created_at: row.created_at,
            last_seen_at: row.last_seen_at,
        }
    }
}

pub async fn load(db: &mut SqliteConnection, id: &str) -> ApiResult<Agent> {
    let row: AgentRow = sqlx::query_as(
        "SELECT id, name, kind, intro, token_hash IS NOT NULL AS connected, created_at, last_seen_at \
         FROM agents WHERE id = ? AND removed_at IS NULL",
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::not_found("Agent"))?;
    Ok(row.into())
}

pub async fn new_pairing_code(
    State(state): State<AppState>,
    who: Principal,
) -> ApiResult<(StatusCode, Json<PairingCode>)> {
    let account_id = who.account_with("agents:write")?;
    let code = secret::code();
    let expires_at = now_ms() + PAIRING_CODE_MS;
    sqlx::query("INSERT INTO pairing_codes (code_hash, account_id, expires_at, max_uses) VALUES (?, ?, ?, ?)")
        .bind(secret::hash(&secret::normalize_code(&code)))
        .bind(account_id)
        .bind(expires_at)
        .bind(AGENTS_PER_CODE)
        .execute(&state.db)
        .await?;
    let message = format!("Set up Home Agents with code {code}. Instructions: {}/install.md", state.public_url);
    Ok((StatusCode::CREATED, Json(PairingCode { code, expires_at, max_agents: AGENTS_PER_CODE, message })))
}

pub async fn pair(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Body(input): Body<Pair>,
) -> ApiResult<(StatusCode, Json<Paired>)> {
    let address = peer.ip().to_string();
    state.code_limit.check(&address)?;
    let name = clean_name(&input.name)?;
    let kind = clean_name(input.kind.as_deref().unwrap_or("other"))?;
    let intro = clean_text(input.intro.as_deref().unwrap_or(""), INTRO_MAX, "Introduction")?;
    let code_hash = secret::hash(&secret::normalize_code(&input.code));
    let now = now_ms();

    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    // One statement checks and counts the use, so the limit holds under concurrency.
    let account_id: Option<String> = sqlx::query_scalar(
        "UPDATE pairing_codes SET uses = uses + 1 \
         WHERE code_hash = ? AND expires_at > ? AND uses < max_uses RETURNING account_id",
    )
    .bind(&code_hash)
    .bind(now)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(account_id) = account_id else {
        let expires_at: Option<i64> = sqlx::query_scalar("SELECT expires_at FROM pairing_codes WHERE code_hash = ?")
            .bind(&code_hash)
            .fetch_optional(&mut *tx)
            .await?;
        return Err(match expires_at {
            None => ApiError::new(StatusCode::NOT_FOUND, "code_invalid", "That pairing code isn't valid."),
            Some(t) if t <= now => {
                ApiError::new(StatusCode::GONE, "code_expired", "That pairing code has expired. Ask for a new one.")
            }
            Some(_) => ApiError::new(
                StatusCode::CONFLICT,
                "code_used",
                "That pairing code has connected all the agents it can. Ask for a new one.",
            ),
        });
    };

    let token = secret::token(secret::AGENT);
    let id = if let Some(id) = input.agent_id {
        // Only a disconnected agent of this account can be reconnected.
        let updated = sqlx::query(
            "UPDATE agents SET token_hash = ?, name = ?, kind = ?, intro = ? \
             WHERE id = ? AND account_id = ? AND token_hash IS NULL AND removed_at IS NULL",
        )
        .bind(secret::hash(&token))
        .bind(&name)
        .bind(&kind)
        .bind(&intro)
        .bind(&id)
        .bind(&account_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if updated == 0 {
            return Err(ApiError::not_found("Disconnected agent"));
        }
        id
    } else {
        let id = new_agent_id(&mut tx, &account_id).await?;
        sqlx::query(
            "INSERT INTO agents (id, account_id, name, kind, intro, token_hash, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(&account_id)
        .bind(&name)
        .bind(&kind)
        .bind(&intro)
        .bind(secret::hash(&token))
        .bind(now)
        .execute(&mut *tx)
        .await?;
        id
    };
    let agent = load(&mut tx, &id).await?;
    tx.commit().await?;
    state.code_limit.give_back(&address);
    state.bus.event(vec![account_id], vec![], &Event::Agents);
    Ok((StatusCode::CREATED, Json(Paired { agent, token })))
}

pub async fn list(State(state): State<AppState>, who: Principal) -> ApiResult<Json<Vec<Agent>>> {
    let account_id = who.account_with("agents:read")?;
    let rows: Vec<AgentRow> = sqlx::query_as(
        "SELECT id, name, kind, intro, token_hash IS NOT NULL AS connected, created_at, last_seen_at \
         FROM agents WHERE account_id = ? AND removed_at IS NULL ORDER BY created_at, id",
    )
    .bind(account_id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(Agent::from).collect()))
}

pub async fn update(
    State(state): State<AppState>,
    who: Principal,
    Path(id): Path<String>,
    Body(input): Body<UpdateAgent>,
) -> ApiResult<Json<Agent>> {
    let account_id = who.account_with("agents:write")?;
    let name = input.name.as_deref().map(clean_name).transpose()?;
    let intro = input.intro.as_deref().map(|text| clean_text(text, INTRO_MAX, "Introduction")).transpose()?;
    let mut db = state.db.acquire().await?;
    let updated = sqlx::query(
        "UPDATE agents SET name = COALESCE(?, name), intro = COALESCE(?, intro) \
         WHERE id = ? AND account_id = ? AND removed_at IS NULL",
    )
    .bind(name)
    .bind(intro)
    .bind(&id)
    .bind(account_id)
    .execute(&mut *db)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(ApiError::not_found("Agent"));
    }
    state.bus.event(vec![account_id.to_owned()], vec![], &Event::Agents);
    Ok(Json(load(&mut db, &id).await?))
}

/// Revoke the agent's token but keep the agent, so it can be paired again.
pub async fn disconnect(
    State(state): State<AppState>,
    who: Principal,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let account_id = who.account_with("agents:write")?;
    let updated =
        sqlx::query("UPDATE agents SET token_hash = NULL WHERE id = ? AND account_id = ? AND removed_at IS NULL")
            .bind(&id)
            .bind(account_id)
            .execute(&state.db)
            .await?
            .rows_affected();
    if updated == 0 {
        return Err(ApiError::not_found("Agent"));
    }
    state.bus.revoked(&id);
    state.bus.event(vec![account_id.to_owned()], vec![], &Event::Agents);
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(State(state): State<AppState>, who: Principal, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let account_id = who.account_with("agents:write")?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    let updated = sqlx::query(
        "UPDATE agents SET token_hash = NULL, removed_at = ? \
         WHERE id = ? AND account_id = ? AND removed_at IS NULL",
    )
    .bind(now_ms())
    .bind(&id)
    .bind(account_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(ApiError::not_found("Agent"));
    }
    chats::leave_all_groups(&mut tx, &id).await?;
    tx.commit().await?;
    state.bus.revoked(&id);
    state.bus.event(vec![account_id.to_owned()], vec![], &Event::Agents);
    Ok(StatusCode::NO_CONTENT)
}
