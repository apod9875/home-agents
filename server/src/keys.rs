//! API keys. Only the owner's own devices manage them, so a leaked key can't mint more.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use ha_protocol::{ApiKey, CreateApiKey, CreatedApiKey, SCOPES};

use crate::{
    AppState,
    auth::Principal,
    clean_name,
    error::{ApiError, ApiResult, Body},
    new_id, now_ms, secret,
};

pub async fn create(
    State(state): State<AppState>,
    who: Principal,
    Body(input): Body<CreateApiKey>,
) -> ApiResult<(StatusCode, Json<CreatedApiKey>)> {
    let (account_id, _) = who.owner_device()?;
    let name = clean_name(&input.name)?;
    if let Some(unknown) = input.scopes.iter().find(|s| !SCOPES.contains(&s.as_str())) {
        return Err(ApiError::bad_request(format!("Unknown scope: {unknown}.")));
    }
    let mut scopes = input.scopes;
    scopes.sort();
    scopes.dedup();
    if scopes.is_empty() {
        return Err(ApiError::bad_request("Choose at least one scope."));
    }
    let (id, secret, now) = (new_id(), secret::token(secret::API_KEY), now_ms());
    sqlx::query("INSERT INTO api_keys (id, account_id, name, scopes, key_hash, created_at) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(&id)
        .bind(account_id)
        .bind(&name)
        .bind(scopes.join(" "))
        .bind(secret::hash(&secret))
        .bind(now)
        .execute(&state.db)
        .await?;
    let key = ApiKey { id, name, scopes, created_at: now, last_used_at: None };
    Ok((StatusCode::CREATED, Json(CreatedApiKey { key, secret })))
}

pub async fn list(State(state): State<AppState>, who: Principal) -> ApiResult<Json<Vec<ApiKey>>> {
    let (account_id, _) = who.owner_device()?;
    let rows: Vec<(String, String, String, i64, Option<i64>)> = sqlx::query_as(
        "SELECT id, name, scopes, created_at, last_used_at FROM api_keys \
         WHERE account_id = ? ORDER BY created_at, id",
    )
    .bind(account_id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(id, name, scopes, created_at, last_used_at)| ApiKey {
                id,
                name,
                scopes: scopes.split(' ').map(str::to_owned).collect(),
                created_at,
                last_used_at,
            })
            .collect(),
    ))
}

pub async fn revoke(State(state): State<AppState>, who: Principal, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let (account_id, _) = who.owner_device()?;
    let removed = sqlx::query("DELETE FROM api_keys WHERE id = ? AND account_id = ?")
        .bind(&id)
        .bind(account_id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if removed == 0 { Err(ApiError::not_found("API key")) } else { Ok(StatusCode::NO_CONTENT) }
}
