use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts},
};

use ha_protocol::{MemberRef, MemberType};

use crate::{
    AppState,
    error::{ApiError, ApiResult},
    now_ms, secret,
};

/// Last-seen times are refreshed at most this often, to keep reads from writing.
const SEEN_EVERY_MS: i64 = 60_000;

#[derive(Debug, Clone)]
pub enum Principal {
    Device { account_id: String, device_id: String },
    Agent { agent_id: String },
    Key { account_id: String, scopes: Vec<String> },
}

impl Principal {
    /// Only one of the person's own devices, never an agent or an API key.
    pub fn owner_device(&self) -> ApiResult<(&str, &str)> {
        match self {
            Self::Device { account_id, device_id } => Ok((account_id, device_id)),
            _ => Err(ApiError::forbidden("Only the owner's own devices can do this.")),
        }
    }

    /// The account, for a device or for an API key that holds `scope`.
    pub fn account_with(&self, scope: &str) -> ApiResult<&str> {
        match self {
            Self::Device { account_id, .. } => Ok(account_id),
            Self::Key { account_id, scopes } if scopes.iter().any(|s| s == scope) => Ok(account_id),
            Self::Key { .. } => Err(ApiError::forbidden(format!("This API key needs the {scope} scope."))),
            Self::Agent { .. } => Err(ApiError::forbidden("Agents can't do this.")),
        }
    }

    /// Who this is inside chats: the person, or the agent itself.
    pub fn member(&self, scope: &str) -> ApiResult<MemberRef> {
        match self {
            Self::Agent { agent_id } => Ok(MemberRef { kind: MemberType::Agent, id: agent_id.clone() }),
            _ => Ok(MemberRef { kind: MemberType::Person, id: self.account_with(scope)?.to_owned() }),
        }
    }
}

fn is_stale(last: Option<i64>, now: i64) -> bool {
    last.is_none_or(|t| now - t >= SEEN_EVERY_MS)
}

impl FromRequestParts<AppState> for Principal {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> ApiResult<Self> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .map(str::trim)
            .ok_or_else(ApiError::unauthorized)?;
        let hash = secret::hash(token);
        let who = identify(state, token, &hash).await?;
        state.request_limit.check(&hash)?;
        Ok(who)
    }
}

async fn identify(state: &AppState, token: &str, hash: &str) -> ApiResult<Principal> {
    let now = now_ms();
    if token.starts_with(secret::DEVICE) {
        let (id, account_id, seen): (String, String, Option<i64>) =
            sqlx::query_as("SELECT id, account_id, last_seen_at FROM devices WHERE token_hash = ?")
                .bind(hash)
                .fetch_optional(&state.db)
                .await?
                .ok_or_else(ApiError::unauthorized)?;
        if is_stale(seen, now) {
            sqlx::query("UPDATE devices SET last_seen_at = ? WHERE id = ?")
                .bind(now)
                .bind(&id)
                .execute(&state.db)
                .await?;
        }
        Ok(Principal::Device { account_id, device_id: id })
    } else if token.starts_with(secret::AGENT) {
        let (id, seen): (String, Option<i64>) =
            sqlx::query_as("SELECT id, last_seen_at FROM agents WHERE token_hash = ? AND removed_at IS NULL")
                .bind(hash)
                .fetch_optional(&state.db)
                .await?
                .ok_or_else(ApiError::unauthorized)?;
        if is_stale(seen, now) {
            sqlx::query("UPDATE agents SET last_seen_at = ? WHERE id = ?")
                .bind(now)
                .bind(&id)
                .execute(&state.db)
                .await?;
        }
        Ok(Principal::Agent { agent_id: id })
    } else if token.starts_with(secret::API_KEY) {
        let (id, account_id, scopes, used): (String, String, String, Option<i64>) =
            sqlx::query_as("SELECT id, account_id, scopes, last_used_at FROM api_keys WHERE key_hash = ?")
                .bind(hash)
                .fetch_optional(&state.db)
                .await?
                .ok_or_else(ApiError::unauthorized)?;
        if is_stale(used, now) {
            sqlx::query("UPDATE api_keys SET last_used_at = ? WHERE id = ?")
                .bind(now)
                .bind(&id)
                .execute(&state.db)
                .await?;
        }
        Ok(Principal::Key { account_id, scopes: scopes.split(' ').map(str::to_owned).collect() })
    } else {
        Err(ApiError::unauthorized())
    }
}
