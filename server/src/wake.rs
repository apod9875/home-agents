//! Wakes an agent by calling its webhook. The call only says that something is
//! waiting. The agent then reads its inbox, so no message text leaves this way.

use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    time::Duration,
};

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use ha_protocol::{MemberRef, Message, Reason, SavedWake, SetWake, Wake, WakeTest};
use hmac::{Hmac, KeyInit, Mac};
use reqwest::{
    Url,
    dns::{Addrs, Name, Resolve, Resolving},
};
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::SqliteConnection;

use crate::{
    AppState,
    auth::Principal,
    clean_text,
    error::{ApiError, ApiResult, Body},
    now_ms, secret,
};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const CAP_MAX: i64 = 1000;
const CHECKIN_MIN: i64 = 5;
const CHECKIN_MAX: i64 = 7 * 24 * 60;
const ATTEMPTS: u32 = 3;

/// Refuses names that lead into the server's own network, so a webhook can't be
/// used to reach things that only the server can see.
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> =
                tokio::net::lookup_host((name.as_str(), 0)).await?.filter(|a| is_public(a.ip())).collect();
            if found.is_empty() {
                return Err("the address isn't on the public internet".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_multicast()
                || ip.is_documentation()
                || a == 0
                || a >= 240
                || (a == 100 && (64..128).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 198 && (18..20).contains(&b)))
        }
        IpAddr::V6(ip) => {
            let s = ip.segments();
            let embedded = |high: u16, low: u16| {
                let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
                is_public(IpAddr::V4(Ipv4Addr::new(a, b, c, d)))
            };
            match s {
                // IPv4 addresses written as IPv6: mapped, translated and 6to4.
                [0, 0, 0, 0, 0, 0xFFFF, high, low] | [0x64, 0xFF9B, 0, 0, 0, 0, high, low] => embedded(high, low),
                [0x2002, high, low, ..] => embedded(high, low),
                // Everything on the public internet is in 2000::/3.
                [first, second, ..] => first & 0xE000 == 0x2000 && !(first == 0x2001 && second == 0x0DB8),
            }
        }
    }
}

pub fn http_client(allow_private: bool) -> Result<reqwest::Client, reqwest::Error> {
    let builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .user_agent("home-agents");
    if allow_private { builder } else { builder.dns_resolver(PublicOnly) }.build()
}

fn check_url(input: &str, allow_private: bool) -> ApiResult<Url> {
    let url = Url::parse(&clean_text(input, 2000, "An address")?)
        .map_err(|_| ApiError::bad_request("That isn't a valid web address."))?;
    if !(url.scheme() == "https" || (allow_private && url.scheme() == "http")) {
        return Err(ApiError::bad_request("The address must start with https://."));
    }
    // Names are checked when they are looked up. Plain numbers never are, so check them here.
    let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
    if !allow_private && host.parse().is_ok_and(|ip| !is_public(ip)) {
        return Err(ApiError::bad_request("The address must be on the public internet."));
    }
    Ok(url)
}

async fn load(db: &mut SqliteConnection, agent_id: &str) -> ApiResult<Wake> {
    let (url, allow_others, daily_cap, checkin_minutes, used_today): (String, bool, i64, Option<i64>, i64) =
        sqlx::query_as(
            "SELECT url, allow_others, daily_cap, checkin_minutes, \
             COALESCE((SELECT count FROM wake_counts c WHERE c.agent_id = w.agent_id AND c.day = ?), 0) \
             FROM wakes w WHERE agent_id = ?",
        )
        .bind(now_ms() / DAY_MS)
        .bind(agent_id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| ApiError::not_found("Webhook"))?;
    Ok(Wake { url, allow_others, daily_cap, checkin_minutes, used_today })
}

async fn require_own(db: &mut SqliteConnection, who: &Principal, scope: &str, agent_id: &str) -> ApiResult<()> {
    let own: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM agents WHERE id = ? AND account_id = ? AND removed_at IS NULL)",
    )
    .bind(agent_id)
    .bind(who.account_with(scope)?)
    .fetch_one(db)
    .await?;
    if own { Ok(()) } else { Err(ApiError::not_found("Agent")) }
}

pub async fn get(State(state): State<AppState>, who: Principal, Path(id): Path<String>) -> ApiResult<Json<Wake>> {
    let mut db = state.db.acquire().await?;
    require_own(&mut db, &who, "agents:read", &id).await?;
    Ok(Json(load(&mut db, &id).await?))
}

/// The signing secret is shown when the webhook is first set, or when a new one is
/// asked for.
pub async fn set(
    State(state): State<AppState>,
    who: Principal,
    Path(id): Path<String>,
    Body(input): Body<SetWake>,
) -> ApiResult<Json<SavedWake>> {
    let url = check_url(&input.url, state.allow_private_webhooks)?;
    if !(1..=CAP_MAX).contains(&input.daily_cap) {
        return Err(ApiError::bad_request(format!("The daily limit must be from 1 to {CAP_MAX}.")));
    }
    if input.checkin_minutes.is_some_and(|m| !(CHECKIN_MIN..=CHECKIN_MAX).contains(&m)) {
        return Err(ApiError::bad_request("A check-in can be every 5 minutes at most, and every 7 days at least."));
    }
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    require_own(&mut tx, &who, "agents:write", &id).await?;
    let old: Option<String> =
        sqlx::query_scalar("SELECT secret FROM wakes WHERE agent_id = ?").bind(&id).fetch_optional(&mut *tx).await?;
    let new = (input.new_secret || old.is_none()).then(|| secret::token(secret::WEBHOOK));
    sqlx::query(
        "INSERT INTO wakes (agent_id, url, secret, allow_others, daily_cap, checkin_minutes, checked_in_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT DO UPDATE SET url = excluded.url, secret = excluded.secret, \
         allow_others = excluded.allow_others, daily_cap = excluded.daily_cap, \
         checkin_minutes = excluded.checkin_minutes, checked_in_at = excluded.checked_in_at",
    )
    .bind(&id)
    .bind(url.as_str())
    .bind(new.clone().or(old))
    .bind(input.allow_others)
    .bind(input.daily_cap)
    .bind(input.checkin_minutes)
    .bind(now_ms())
    .execute(&mut *tx)
    .await?;
    let wake = load(&mut tx, &id).await?;
    tx.commit().await?;
    Ok(Json(SavedWake { wake, secret: new }))
}

pub async fn remove(State(state): State<AppState>, who: Principal, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let mut db = state.db.acquire().await?;
    require_own(&mut db, &who, "agents:write", &id).await?;
    let removed =
        sqlx::query("DELETE FROM wakes WHERE agent_id = ?").bind(&id).execute(&mut *db).await?.rows_affected();
    if removed == 0 { Err(ApiError::not_found("Webhook")) } else { Ok(StatusCode::NO_CONTENT) }
}

/// Call the webhook once and say what happened.
pub async fn test(State(state): State<AppState>, who: Principal, Path(id): Path<String>) -> ApiResult<Json<WakeTest>> {
    let mut db = state.db.acquire().await?;
    require_own(&mut db, &who, "agents:write", &id).await?;
    state.message_limit.check(&format!("wake-test:{id}"))?;
    let (url, secret): (String, String) = sqlx::query_as("SELECT url, secret FROM wakes WHERE agent_id = ?")
        .bind(&id)
        .fetch_optional(&mut *db)
        .await?
        .ok_or_else(|| ApiError::not_found("Webhook"))?;
    drop(db);
    let result = call(&state, &url, &secret, &json!({"type": "test", "agentId": id})).await;
    Ok(Json(match result {
        Ok(status) => WakeTest { ok: status.is_success(), detail: format!("The webhook answered {status}.") },
        Err(error) => WakeTest { ok: false, detail: describe(&error) },
    }))
}

fn describe(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        "The webhook took too long to answer.".into()
    } else {
        "The webhook couldn't be reached.".into()
    }
}

/// `v1=` and the HMAC-SHA256 of `timestamp.body`, in hex.
fn sign(secret: &str, timestamp: i64, body: &str) -> String {
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
    mac.update(format!("{timestamp}.{body}").as_bytes());
    let hex: String = mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect();
    format!("v1={hex}")
}

async fn call(state: &AppState, url: &str, secret: &str, body: &Value) -> Result<reqwest::StatusCode, reqwest::Error> {
    let (body, timestamp) = (body.to_string(), now_ms() / 1000);
    let response = state
        .webhooks
        .post(url)
        .header("Content-Type", "application/json")
        .header("HA-Timestamp", timestamp)
        .header("HA-Signature", sign(secret, timestamp, &body))
        .body(body)
        .send()
        .await?;
    Ok(response.status())
}

/// Count one wake against today's limit. False when the limit is reached.
async fn count(db: &mut SqliteConnection, agent_id: &str, cap: i64) -> ApiResult<bool> {
    let counted: Option<i64> = sqlx::query_scalar(
        "INSERT INTO wake_counts (agent_id, day, count) VALUES (?, ?, 1) \
         ON CONFLICT DO UPDATE SET count = count + 1 WHERE count < ? RETURNING count",
    )
    .bind(agent_id)
    .bind(now_ms() / DAY_MS)
    .bind(cap)
    .fetch_optional(db)
    .await?;
    Ok(counted.is_some())
}

/// Try a few times in the background. The message also waits in the inbox, so a
/// webhook that stays down loses nothing.
fn deliver(state: &AppState, agent_id: String, url: String, secret: String, body: Value) {
    let state = state.clone();
    tokio::spawn(async move {
        for attempt in 1..=ATTEMPTS {
            match call(&state, &url, &secret, &body).await {
                Ok(status) if !status.is_server_error() => {
                    if !status.is_success() {
                        tracing::info!(%agent_id, %status, "webhook refused the call");
                    }
                    return;
                }
                Ok(status) => tracing::info!(%agent_id, attempt, %status, "webhook failed"),
                Err(error) => tracing::info!(%agent_id, attempt, error = describe(&error), "webhook failed"),
            }
            if attempt < ATTEMPTS {
                tokio::time::sleep(state.webhook_retry * attempt).await;
            }
        }
    });
}

/// Wake the agents that were just notified of a message.
pub async fn message(state: &AppState, notified: &[(String, Reason)], message: &Message) -> ApiResult<()> {
    let sender = MemberRef { kind: message.sender.kind, id: message.sender.id.clone() };
    for (agent_id, reason) in notified {
        let mut db = state.db.acquire().await?;
        let hook: Option<(String, String, i64, bool, bool)> = sqlx::query_as(
            "SELECT w.url, w.secret, w.daily_cap, w.allow_others, \
             me.account_id = COALESCE((SELECT account_id FROM agents WHERE ?1 = 'agent' AND id = ?2), ?2) \
             FROM wakes w JOIN agents me ON me.id = w.agent_id WHERE w.agent_id = ?3",
        )
        .bind(sender.kind.as_str())
        .bind(&sender.id)
        .bind(agent_id)
        .fetch_optional(&mut *db)
        .await?;
        let Some((url, secret, cap, allow_others, from_owner)) = hook else { continue };
        if !(from_owner || allow_others) || !count(&mut db, agent_id, cap).await? {
            continue;
        }
        let body = json!({
            "type": "message",
            "agentId": agent_id,
            "chatId": message.chat_id,
            "messageId": message.id,
            "reason": reason,
            "fromOwner": from_owner,
        });
        deliver(state, agent_id.clone(), url, secret, body);
    }
    Ok(())
}

/// Wake every agent whose check-in is due.
pub async fn check_ins(state: &AppState) -> ApiResult<()> {
    let now = now_ms();
    let due: Vec<(String, String, String, i64)> = sqlx::query_as(
        "UPDATE wakes SET checked_in_at = ?1 WHERE checkin_minutes IS NOT NULL \
         AND checked_in_at + checkin_minutes * 60000 <= ?1 \
         AND agent_id IN (SELECT id FROM agents WHERE token_hash IS NOT NULL AND removed_at IS NULL) \
         RETURNING agent_id, url, secret, daily_cap",
    )
    .bind(now)
    .fetch_all(&state.db)
    .await?;
    for (agent_id, url, secret, cap) in due {
        if count(&mut *state.db.acquire().await?, &agent_id, cap).await? {
            let body = json!({"type": "check_in", "agentId": agent_id});
            deliver(state, agent_id, url, secret, body);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wak_1_signature_matches_a_known_value() {
        // printf '1700000000.{"type":"test"}' | openssl dgst -sha256 -hmac secret
        let expected = "v1=5164242d2d7c1061af198b4bfea622c8f5aeec1b9276e38d50a14d7f9dd39bee";
        assert_eq!(sign("secret", 1_700_000_000, r#"{"type":"test"}"#), expected);
    }

    #[test]
    fn webhooks_stay_out_of_private_networks() {
        for private in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "::1",
            "::",
            "fe80::1",
            "fd00::1",
            "::ffff:127.0.0.1",
            "64:ff9b::a9fe:a9fe",
            "2002:7f00:1::",
        ] {
            assert!(!is_public(private.parse().unwrap()), "{private}");
        }
        for public in ["1.1.1.1", "93.184.216.34", "2606:4700:4700::1111", "::ffff:1.1.1.1"] {
            assert!(is_public(public.parse().unwrap()), "{public}");
        }
        for bad in ["http://example.com", "https://127.0.0.1/x", "https://[::1]/", "https://2130706433/", "ftp://a.b"] {
            assert!(check_url(bad, false).is_err(), "{bad}");
        }
        assert!(check_url("https://example.com/hook", false).is_ok());
        assert!(check_url("http://192.168.1.5:9000/hook", true).is_ok());
    }
}
