//! Friends, invites, blocks and reports. Only the person's own devices use these.

use std::net::SocketAddr;

use axum::{
    Json,
    extract::{ConnectInfo, Path, State},
    http::StatusCode,
};
use ha_protocol::{
    AcceptInvite, AgentCard, Block, CreateReport, CreatedInvite, Event, Friend, FriendRequest, FriendRequests, Invite,
    Member, MemberRef, MemberType, SendFriendRequest,
};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

use crate::{
    AppState,
    auth::Principal,
    chats, clean_text,
    error::{ApiError, ApiResult, Body},
    messages, new_id, now_ms, secret,
};

const INVITE_MS: i64 = 7 * 24 * 60 * 60 * 1000;
const INVITES_MAX: i64 = 20;
const NOTE_MAX: usize = 300;
const REASON_MAX: usize = 1000;

pub async fn are_friends(db: &mut SqliteConnection, a: &str, b: &str) -> ApiResult<bool> {
    Ok(sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM friends WHERE account_id = ? AND friend_id = ?)")
        .bind(a)
        .bind(b)
        .fetch_one(db)
        .await?)
}

/// True when either person has blocked the other.
async fn blocked_between(db: &mut SqliteConnection, a: &str, b: &str) -> ApiResult<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM blocks WHERE target_type = 'person' \
         AND ((account_id = ?1 AND target_id = ?2) OR (account_id = ?2 AND target_id = ?1)))",
    )
    .bind(a)
    .bind(b)
    .fetch_one(db)
    .await?)
}

/// True when this agent's owner has blocked the sender, or the sender's owner.
pub async fn agent_ignores(db: &mut SqliteConnection, agent_id: &str, sender: &MemberRef) -> ApiResult<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM blocks b JOIN agents me ON me.account_id = b.account_id WHERE me.id = ?1 \
         AND ((b.target_type = ?2 AND b.target_id = ?3) \
           OR (b.target_type = 'person' AND ?2 = 'agent' \
             AND b.target_id = (SELECT account_id FROM agents WHERE id = ?3))))",
    )
    .bind(agent_id)
    .bind(sender.kind.as_str())
    .bind(&sender.id)
    .fetch_one(db)
    .await?)
}

async fn befriend(db: &mut SqliteConnection, a: &str, b: &str) -> ApiResult<()> {
    for (one, other) in [(a, b), (b, a)] {
        sqlx::query("INSERT INTO friends (account_id, friend_id, created_at) VALUES (?, ?, ?) ON CONFLICT DO NOTHING")
            .bind(one)
            .bind(other)
            .bind(now_ms())
            .execute(&mut *db)
            .await?;
    }
    forget_requests(db, a, b).await
}

async fn forget_requests(db: &mut SqliteConnection, a: &str, b: &str) -> ApiResult<()> {
    sqlx::query("DELETE FROM friend_requests WHERE (from_id = ?1 AND to_id = ?2) OR (from_id = ?2 AND to_id = ?1)")
        .bind(a)
        .bind(b)
        .execute(db)
        .await?;
    Ok(())
}

async fn unfriend(db: &mut SqliteConnection, a: &str, b: &str) -> ApiResult<bool> {
    let removed = sqlx::query(
        "DELETE FROM friends WHERE (account_id = ?1 AND friend_id = ?2) OR (account_id = ?2 AND friend_id = ?1)",
    )
    .bind(a)
    .bind(b)
    .execute(db)
    .await?
    .rows_affected();
    Ok(removed > 0)
}

async fn load_friend(db: &mut SqliteConnection, account_id: &str, friend_id: &str) -> ApiResult<Friend> {
    let (name, since): (String, i64) = sqlx::query_as(
        "SELECT a.name, f.created_at FROM friends f JOIN accounts a ON a.id = f.friend_id \
         WHERE f.account_id = ? AND f.friend_id = ?",
    )
    .bind(account_id)
    .bind(friend_id)
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(|| ApiError::not_found("Friend"))?;
    let agents: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT id, name, kind, intro FROM agents WHERE account_id = ? AND removed_at IS NULL ORDER BY created_at, id",
    )
    .bind(friend_id)
    .fetch_all(db)
    .await?;
    let agents = agents.into_iter().map(|(id, name, kind, intro)| AgentCard { id, name, kind, intro }).collect();
    Ok(Friend { id: friend_id.to_owned(), name, agents, since })
}

pub async fn list(State(state): State<AppState>, who: Principal) -> ApiResult<Json<Vec<Friend>>> {
    let (account_id, _) = who.owner_device()?;
    let mut db = state.db.acquire().await?;
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT f.friend_id FROM friends f JOIN accounts a ON a.id = f.friend_id \
         WHERE f.account_id = ? ORDER BY a.name COLLATE NOCASE, a.id",
    )
    .bind(account_id)
    .fetch_all(&mut *db)
    .await?;
    let mut friends = Vec::with_capacity(ids.len());
    for id in &ids {
        friends.push(load_friend(&mut db, account_id, id).await?);
    }
    Ok(Json(friends))
}

pub async fn remove(State(state): State<AppState>, who: Principal, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let (account_id, _) = who.owner_device()?;
    if !unfriend(&mut *state.db.acquire().await?, account_id, &id).await? {
        return Err(ApiError::not_found("Friend"));
    }
    state.bus.event(vec![account_id.to_owned(), id], vec![], &Event::Friends);
    Ok(StatusCode::NO_CONTENT)
}

/// Ask someone you share a chat with. Anyone else needs an invite.
pub async fn send_request(
    State(state): State<AppState>,
    who: Principal,
    Body(input): Body<SendFriendRequest>,
) -> ApiResult<(StatusCode, Json<FriendRequest>)> {
    let (account_id, _) = who.owner_device()?;
    let to = input.account_id;
    let note = clean_text(&input.note, NOTE_MAX, "A note")?;
    if to == account_id {
        return Err(ApiError::bad_request("That's you."));
    }
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    let share_a_chat: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM members a JOIN members b ON b.chat_id = a.chat_id \
         WHERE a.member_type = 'person' AND a.member_id = ? AND b.member_type = 'person' AND b.member_id = ?)",
    )
    .bind(account_id)
    .bind(&to)
    .fetch_one(&mut *tx)
    .await?;
    if !share_a_chat || blocked_between(&mut tx, account_id, &to).await? {
        return Err(ApiError::not_found("Person"));
    }
    if are_friends(&mut tx, account_id, &to).await? {
        return Err(ApiError::new(StatusCode::CONFLICT, "already_friends", "You are already friends."));
    }
    let from_id: Option<String> = sqlx::query_scalar(
        "SELECT from_id FROM friend_requests WHERE (from_id = ?1 AND to_id = ?2) OR (from_id = ?2 AND to_id = ?1)",
    )
    .bind(account_id)
    .bind(&to)
    .fetch_optional(&mut *tx)
    .await?;
    match from_id {
        Some(id) if id == account_id => {
            return Err(ApiError::new(StatusCode::CONFLICT, "already_sent", "You have already asked them."));
        }
        Some(_) => {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "request_waiting",
                "They have already asked you. Accept their request.",
            ));
        }
        None => {}
    }
    let id = new_id();
    sqlx::query("INSERT INTO friend_requests (id, from_id, to_id, note, created_at) VALUES (?, ?, ?, ?, ?)")
        .bind(&id)
        .bind(account_id)
        .bind(&to)
        .bind(note)
        .bind(now_ms())
        .execute(&mut *tx)
        .await?;
    let requests = load_requests(&mut tx, account_id).await?;
    tx.commit().await?;
    state.bus.event(vec![account_id.to_owned(), to], vec![], &Event::Friends);
    let request = requests.outgoing.into_iter().find(|r| r.id == id).ok_or_else(|| ApiError::not_found("Request"))?;
    Ok((StatusCode::CREATED, Json(request)))
}

async fn load_requests(db: &mut SqliteConnection, account_id: &str) -> ApiResult<FriendRequests> {
    let rows: Vec<(String, String, String, String, i64, bool)> = sqlx::query_as(
        "SELECT r.id, a.id, a.name, r.note, r.created_at, r.to_id = ?1 FROM friend_requests r \
         JOIN accounts a ON a.id = CASE WHEN r.to_id = ?1 THEN r.from_id ELSE r.to_id END \
         WHERE r.to_id = ?1 OR r.from_id = ?1 ORDER BY r.created_at DESC, r.id",
    )
    .bind(account_id)
    .fetch_all(db)
    .await?;
    let mut requests = FriendRequests { incoming: vec![], outgoing: vec![] };
    for (id, person_id, name, note, created_at, is_incoming) in rows {
        let person = Member { kind: MemberType::Person, id: person_id, name };
        let list = if is_incoming { &mut requests.incoming } else { &mut requests.outgoing };
        list.push(FriendRequest { id, person, note, created_at });
    }
    Ok(requests)
}

pub async fn list_requests(State(state): State<AppState>, who: Principal) -> ApiResult<Json<FriendRequests>> {
    let (account_id, _) = who.owner_device()?;
    Ok(Json(load_requests(&mut *state.db.acquire().await?, account_id).await?))
}

pub async fn accept_request(
    State(state): State<AppState>,
    who: Principal,
    Path(id): Path<String>,
) -> ApiResult<Json<Friend>> {
    let (account_id, _) = who.owner_device()?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    let from: String = sqlx::query_scalar("SELECT from_id FROM friend_requests WHERE id = ? AND to_id = ?")
        .bind(&id)
        .bind(account_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::not_found("Request"))?;
    befriend(&mut tx, account_id, &from).await?;
    let friend = load_friend(&mut tx, account_id, &from).await?;
    tx.commit().await?;
    state.bus.event(vec![account_id.to_owned(), from], vec![], &Event::Friends);
    Ok(Json(friend))
}

/// Decline a request, or take back your own.
pub async fn delete_request(
    State(state): State<AppState>,
    who: Principal,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let (account_id, _) = who.owner_device()?;
    let people: Option<(String, String)> = sqlx::query_as(
        "DELETE FROM friend_requests WHERE id = ?1 AND (from_id = ?2 OR to_id = ?2) RETURNING from_id, to_id",
    )
    .bind(&id)
    .bind(account_id)
    .fetch_optional(&state.db)
    .await?;
    let (from, to) = people.ok_or_else(|| ApiError::not_found("Request"))?;
    state.bus.event(vec![from, to], vec![], &Event::Friends);
    Ok(StatusCode::NO_CONTENT)
}

pub async fn create_invite(
    State(state): State<AppState>,
    who: Principal,
) -> ApiResult<(StatusCode, Json<CreatedInvite>)> {
    let (account_id, _) = who.owner_device()?;
    let (id, code, now) = (new_id(), secret::invite(), now_ms());
    let expires_at = now + INVITE_MS;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query("DELETE FROM invites WHERE expires_at <= ?").bind(now).execute(&mut *tx).await?;
    let active: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM invites WHERE account_id = ?")
        .bind(account_id)
        .fetch_one(&mut *tx)
        .await?;
    if active >= INVITES_MAX {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "too_many_invites",
            format!("You can have {INVITES_MAX} invites at a time. Delete one first."),
        ));
    }
    sqlx::query("INSERT INTO invites (id, account_id, code_hash, created_at, expires_at) VALUES (?, ?, ?, ?, ?)")
        .bind(&id)
        .bind(account_id)
        .bind(secret::hash(&code))
        .bind(now)
        .bind(expires_at)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    let link = format!("homeagents://invite?code={code}&server={}", escape(&state.public_url));
    Ok((StatusCode::CREATED, Json(CreatedInvite { invite: Invite { id, created_at: now, expires_at }, code, link })))
}

/// Percent-encode for use as a query value.
fn escape(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub async fn list_invites(State(state): State<AppState>, who: Principal) -> ApiResult<Json<Vec<Invite>>> {
    let (account_id, _) = who.owner_device()?;
    let rows: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT id, created_at, expires_at FROM invites WHERE account_id = ? AND expires_at > ? ORDER BY created_at, id",
    )
    .bind(account_id)
    .bind(now_ms())
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(|(id, created_at, expires_at)| Invite { id, created_at, expires_at }).collect()))
}

pub async fn delete_invite(
    State(state): State<AppState>,
    who: Principal,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let (account_id, _) = who.owner_device()?;
    let removed = sqlx::query("DELETE FROM invites WHERE id = ? AND account_id = ?")
        .bind(&id)
        .bind(account_id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if removed == 0 { Err(ApiError::not_found("Invite")) } else { Ok(StatusCode::NO_CONTENT) }
}

/// Whoever made the invite already agreed, so this makes you friends at once.
pub async fn accept_invite(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    who: Principal,
    Body(input): Body<AcceptInvite>,
) -> ApiResult<Json<Friend>> {
    let (account_id, _) = who.owner_device()?;
    state.code_limit.check(&peer.ip().to_string())?;
    let invalid = || ApiError::new(StatusCode::NOT_FOUND, "invite_invalid", "That invite isn't valid or has expired.");
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    let from: String = sqlx::query_scalar("SELECT account_id FROM invites WHERE code_hash = ? AND expires_at > ?")
        .bind(secret::hash(input.code.trim()))
        .bind(now_ms())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(invalid)?;
    if from == account_id {
        return Err(ApiError::bad_request("That's your own invite. Send it to someone else."));
    }
    if blocked_between(&mut tx, account_id, &from).await? {
        return Err(invalid());
    }
    befriend(&mut tx, account_id, &from).await?;
    let friend = load_friend(&mut tx, account_id, &from).await?;
    tx.commit().await?;
    state.bus.event(vec![account_id.to_owned(), from], vec![], &Event::Friends);
    Ok(Json(friend))
}

/// The target of a block or report: someone else, or someone else's agent.
async fn check_target(db: &mut SqliteConnection, account_id: &str, target: &MemberRef) -> ApiResult<()> {
    let owner: Option<String> = match target.kind {
        MemberType::Person => sqlx::query_scalar("SELECT id FROM accounts WHERE id = ?"),
        MemberType::Agent => sqlx::query_scalar("SELECT account_id FROM agents WHERE id = ?"),
    }
    .bind(&target.id)
    .fetch_optional(db)
    .await?;
    match owner {
        None => Err(ApiError::not_found("Member")),
        Some(owner) if owner == account_id => {
            Err(ApiError::bad_request("That's you or your own agent. Remove the agent instead."))
        }
        Some(_) => Ok(()),
    }
}

pub async fn list_blocks(State(state): State<AppState>, who: Principal) -> ApiResult<Json<Vec<Block>>> {
    let (account_id, _) = who.owner_device()?;
    let rows: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT b.target_type, b.target_id, COALESCE(a.name, p.name, ''), b.created_at FROM blocks b \
         LEFT JOIN agents a ON b.target_type = 'agent' AND a.id = b.target_id \
         LEFT JOIN accounts p ON b.target_type = 'person' AND p.id = b.target_id \
         WHERE b.account_id = ? ORDER BY b.created_at DESC, b.target_id",
    )
    .bind(account_id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(kind, id, name, created_at)| Block {
                member: Member { kind: chats::member_type(&kind), id, name },
                created_at,
            })
            .collect(),
    ))
}

/// Blocking a person also ends the friendship.
pub async fn block(
    State(state): State<AppState>,
    who: Principal,
    Body(target): Body<MemberRef>,
) -> ApiResult<StatusCode> {
    let (account_id, _) = who.owner_device()?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    check_target(&mut tx, account_id, &target).await?;
    sqlx::query(
        "INSERT INTO blocks (account_id, target_type, target_id, created_at) VALUES (?, ?, ?, ?) ON CONFLICT DO NOTHING",
    )
    .bind(account_id)
    .bind(target.kind.as_str())
    .bind(&target.id)
    .bind(now_ms())
    .execute(&mut *tx)
    .await?;
    let mut tell = vec![account_id.to_owned()];
    if target.kind == MemberType::Person {
        forget_requests(&mut tx, account_id, &target.id).await?;
        if unfriend(&mut tx, account_id, &target.id).await? {
            tell.push(target.id);
        }
    }
    tx.commit().await?;
    state.bus.event(tell, vec![], &Event::Friends);
    Ok(StatusCode::NO_CONTENT)
}

pub async fn unblock(
    State(state): State<AppState>,
    who: Principal,
    Path((kind, id)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    let (account_id, _) = who.owner_device()?;
    let removed = sqlx::query("DELETE FROM blocks WHERE account_id = ? AND target_type = ? AND target_id = ?")
        .bind(account_id)
        .bind(&kind)
        .bind(&id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if removed == 0 {
        return Err(ApiError::not_found("Block"));
    }
    state.bus.event(vec![account_id.to_owned()], vec![], &Event::Friends);
    Ok(StatusCode::NO_CONTENT)
}

pub async fn report(
    State(state): State<AppState>,
    who: Principal,
    Body(input): Body<CreateReport>,
) -> ApiResult<StatusCode> {
    let (account_id, _) = who.owner_device()?;
    let reason = clean_text(&input.reason, REASON_MAX, "A reason")?;
    if reason.is_empty() {
        return Err(ApiError::bad_request("Say what is wrong."));
    }
    let mut db = state.db.acquire().await?;
    check_target(&mut db, account_id, &input.member).await?;
    let me = who.member("chats:read")?;
    let message = match &input.message_id {
        Some(id) => {
            let message = messages::by_id(&mut db, id).await?;
            chats::require_access(&mut db, &message.chat_id, &me).await.map_err(|_| ApiError::not_found("Message"))?;
            if message.sender.kind != input.member.kind || message.sender.id != input.member.id {
                return Err(ApiError::bad_request("They didn't send that message."));
            }
            Some(message.text)
        }
        None => None,
    };
    sqlx::query(
        "INSERT INTO reports (id, reporter_id, target_type, target_id, message_id, message, reason, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(new_id())
    .bind(account_id)
    .bind(input.member.kind.as_str())
    .bind(&input.member.id)
    .bind(&input.message_id)
    .bind(message)
    .bind(reason)
    .bind(now_ms())
    .execute(&mut *db)
    .await?;
    tracing::warn!("new report, read it with: ha-server reports");
    Ok(StatusCode::NO_CONTENT)
}

/// Every report, newest first, as one JSON object per line.
pub async fn read_reports(database: &std::path::Path) -> Result<Vec<String>, sqlx::Error> {
    let mut db =
        SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(database).read_only(true)).await?;
    sqlx::query_scalar(
        "SELECT json_object('id', id, 'reporter', reporter_id, 'type', target_type, 'target', target_id, \
         'messageId', message_id, 'message', message, 'reason', reason, 'createdAt', created_at) \
         FROM reports ORDER BY created_at DESC, id DESC",
    )
    .fetch_all(&mut db)
    .await
}
