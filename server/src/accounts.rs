//! Accounts without sign-in, linked devices and recovery.

use std::net::SocketAddr;

use axum::{
    Json,
    extract::{ConnectInfo, Path, State},
    http::StatusCode,
};
use ha_protocol::{
    Account, CreateAccount, Device, LinkCode, LinkDevice, Me, RecoverAccount, RecoveryKey, Session, UpdateMe,
};
use sqlx::SqliteConnection;

use crate::{
    AppState, agents,
    auth::Principal,
    clean_name,
    error::{ApiError, ApiResult, Body},
    new_id, now_ms, secret,
};

const LINK_CODE_MS: i64 = 10 * 60 * 1000;
const DEFAULT_NAME: &str = "Me";
const DEFAULT_DEVICE: &str = "This device";

async fn load_account(db: &mut SqliteConnection, id: &str) -> ApiResult<Account> {
    let (name, has_recovery_key, created_at): (String, bool, i64) =
        sqlx::query_as("SELECT name, recovery_hash IS NOT NULL, created_at FROM accounts WHERE id = ?")
            .bind(id)
            .fetch_optional(db)
            .await?
            .ok_or_else(|| ApiError::not_found("Account"))?;
    Ok(Account { id: id.to_owned(), name, has_recovery_key, created_at })
}

/// Add a device to an account and issue its credential.
async fn add_device(db: &mut SqliteConnection, account_id: &str, name: Option<&str>) -> ApiResult<Session> {
    let name = clean_name(name.unwrap_or(DEFAULT_DEVICE))?;
    let (id, token, now) = (new_id(), secret::token(secret::DEVICE), now_ms());
    sqlx::query("INSERT INTO devices (id, account_id, name, token_hash, created_at) VALUES (?, ?, ?, ?, ?)")
        .bind(&id)
        .bind(account_id)
        .bind(&name)
        .bind(secret::hash(&token))
        .bind(now)
        .execute(&mut *db)
        .await?;
    let account = load_account(db, account_id).await?;
    let device = Device { id, name, created_at: now, last_seen_at: None, current: true };
    Ok(Session { account, device, token })
}

pub async fn create(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Body(input): Body<CreateAccount>,
) -> ApiResult<(StatusCode, Json<Session>)> {
    let name = clean_name(input.name.as_deref().unwrap_or(DEFAULT_NAME))?;
    state.account_limit.check(&peer.ip().to_string())?;
    let id = new_id();
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query("INSERT INTO accounts (id, name, created_at) VALUES (?, ?, ?)")
        .bind(&id)
        .bind(&name)
        .bind(now_ms())
        .execute(&mut *tx)
        .await?;
    let session = add_device(&mut tx, &id, input.device_name.as_deref()).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(session)))
}

pub async fn recover(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Body(input): Body<RecoverAccount>,
) -> ApiResult<(StatusCode, Json<Session>)> {
    state.code_limit.check(&peer.ip().to_string())?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    let account_id: String = sqlx::query_scalar("SELECT id FROM accounts WHERE recovery_hash = ?")
        .bind(secret::hash(input.recovery_key.trim()))
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "key_invalid", "That recovery key isn't valid."))?;
    let session = add_device(&mut tx, &account_id, input.device_name.as_deref()).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(session)))
}

pub async fn me(State(state): State<AppState>, who: Principal) -> ApiResult<Json<Me>> {
    let mut db = state.db.acquire().await?;
    Ok(Json(match &who {
        Principal::Device { account_id, .. } | Principal::Key { account_id, .. } => {
            Me::Person { account: load_account(&mut db, account_id).await? }
        }
        Principal::Agent { agent_id } => Me::Agent { agent: agents::load(&mut db, agent_id).await? },
    }))
}

pub async fn update_me(
    State(state): State<AppState>,
    who: Principal,
    Body(input): Body<UpdateMe>,
) -> ApiResult<Json<Account>> {
    let (account_id, _) = who.owner_device()?;
    let mut db = state.db.acquire().await?;
    sqlx::query("UPDATE accounts SET name = ? WHERE id = ?")
        .bind(clean_name(&input.name)?)
        .bind(account_id)
        .execute(&mut *db)
        .await?;
    Ok(Json(load_account(&mut db, account_id).await?))
}

/// Issue a new recovery key. Any earlier key stops working.
pub async fn new_recovery_key(State(state): State<AppState>, who: Principal) -> ApiResult<Json<RecoveryKey>> {
    let (account_id, _) = who.owner_device()?;
    let recovery_key = secret::token(secret::RECOVERY);
    sqlx::query("UPDATE accounts SET recovery_hash = ? WHERE id = ?")
        .bind(secret::hash(&recovery_key))
        .bind(account_id)
        .execute(&state.db)
        .await?;
    Ok(Json(RecoveryKey { recovery_key }))
}

pub async fn list_devices(State(state): State<AppState>, who: Principal) -> ApiResult<Json<Vec<Device>>> {
    let (account_id, device_id) = who.owner_device()?;
    let rows: Vec<(String, String, i64, Option<i64>)> = sqlx::query_as(
        "SELECT id, name, created_at, last_seen_at FROM devices WHERE account_id = ? ORDER BY created_at, id",
    )
    .bind(account_id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(id, name, created_at, last_seen_at)| Device {
                current: id == device_id,
                id,
                name,
                created_at,
                last_seen_at,
            })
            .collect(),
    ))
}

pub async fn new_link_code(State(state): State<AppState>, who: Principal) -> ApiResult<(StatusCode, Json<LinkCode>)> {
    let (account_id, _) = who.owner_device()?;
    let (code, now) = (secret::code(), now_ms());
    let expires_at = now + LINK_CODE_MS;
    sqlx::query("DELETE FROM link_codes WHERE expires_at < ?").bind(now).execute(&state.db).await?;
    sqlx::query("INSERT INTO link_codes (code_hash, account_id, expires_at) VALUES (?, ?, ?)")
        .bind(secret::hash(&secret::normalize_code(&code)))
        .bind(account_id)
        .bind(expires_at)
        .execute(&state.db)
        .await?;
    Ok((StatusCode::CREATED, Json(LinkCode { code, expires_at })))
}

pub async fn link_device(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Body(input): Body<LinkDevice>,
) -> ApiResult<(StatusCode, Json<Session>)> {
    let address = peer.ip().to_string();
    state.code_limit.check(&address)?;
    let now = now_ms();
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    // One statement claims the code, so two devices can't both use it.
    let account_id: String = sqlx::query_scalar(
        "UPDATE link_codes SET used_at = ? WHERE code_hash = ? AND used_at IS NULL AND expires_at > ? \
         RETURNING account_id",
    )
    .bind(now)
    .bind(secret::hash(&secret::normalize_code(&input.code)))
    .bind(now)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "code_invalid", "That code isn't valid or has expired."))?;
    let session = add_device(&mut tx, &account_id, input.device_name.as_deref()).await?;
    tx.commit().await?;
    state.code_limit.give_back(&address);
    Ok((StatusCode::CREATED, Json(session)))
}

pub async fn remove_device(
    State(state): State<AppState>,
    who: Principal,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let (account_id, _) = who.owner_device()?;
    // The last device may only go once a recovery key exists, or the account is lost.
    let removed = sqlx::query(
        "DELETE FROM devices WHERE id = ?1 AND account_id = ?2 AND ( \
           (SELECT COUNT(*) FROM devices WHERE account_id = ?2) > 1 \
           OR (SELECT recovery_hash FROM accounts WHERE id = ?2) IS NOT NULL)",
    )
    .bind(&id)
    .bind(account_id)
    .execute(&state.db)
    .await?
    .rows_affected();
    if removed == 1 {
        state.bus.revoked(&id);
        return Ok(StatusCode::NO_CONTENT);
    }
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM devices WHERE id = ? AND account_id = ?)")
        .bind(&id)
        .bind(account_id)
        .fetch_one(&state.db)
        .await?;
    Err(if exists {
        ApiError::new(
            StatusCode::CONFLICT,
            "last_device",
            "This is your only device. Create a recovery key before removing it.",
        )
    } else {
        ApiError::not_found("Device")
    })
}
