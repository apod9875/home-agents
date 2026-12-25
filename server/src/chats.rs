//! Chats and their members.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use ha_protocol::{AddMembers, Chat, ChatKind, CreateChat, Event, Member, MemberRef, MemberType, Style, UpdateChat};
use sqlx::SqliteConnection;

use crate::{
    AppState,
    auth::Principal,
    clean_name, clean_text,
    error::{ApiError, ApiResult, Body},
    friends, messages, new_id, now_ms, styles, work,
};

const GROUP_MAX: usize = 50;
const INSTRUCTIONS_MAX: usize = 4000;

pub fn member_type(stored: &str) -> MemberType {
    if stored == "agent" { MemberType::Agent } else { MemberType::Person }
}

pub fn parse_style(stored: &str) -> ApiResult<Style> {
    serde_json::from_str(stored).map_err(|error| ApiError::internal(&error))
}

fn write_style(style: &Style) -> ApiResult<String> {
    serde_json::to_string(style).map_err(|error| ApiError::internal(&error))
}

/// People who see this chat: its members, or, when only agents talk in it, the
/// owners of those agents.
pub async fn audience(db: &mut SqliteConnection, chat_id: &str) -> ApiResult<Vec<String>> {
    let people: Vec<String> =
        sqlx::query_scalar("SELECT member_id FROM members WHERE chat_id = ? AND member_type = 'person'")
            .bind(chat_id)
            .fetch_all(&mut *db)
            .await?;
    if !people.is_empty() {
        return Ok(people);
    }
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT a.account_id FROM members m JOIN agents a ON a.id = m.member_id \
         WHERE m.chat_id = ? AND m.member_type = 'agent'",
    )
    .bind(chat_id)
    .fetch_all(db)
    .await?)
}

/// Chats a stranger asks about look the same as chats that don't exist.
pub async fn require_access(db: &mut SqliteConnection, chat_id: &str, who: &MemberRef) -> ApiResult<()> {
    let allowed =
        match who.kind {
            MemberType::Person => audience(db, chat_id).await?.contains(&who.id),
            MemberType::Agent => sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM members WHERE chat_id = ? AND member_type = 'agent' AND member_id = ?)",
            )
            .bind(chat_id)
            .bind(&who.id)
            .fetch_one(db)
            .await?,
        };
    if allowed { Ok(()) } else { Err(ApiError::not_found("Chat")) }
}

/// The owner of a group this person belongs to.
async fn group_owner(db: &mut SqliteConnection, chat_id: &str, who: &MemberRef) -> ApiResult<String> {
    require_access(&mut *db, chat_id, who).await?;
    let (kind, owner): (String, String) =
        sqlx::query_as("SELECT kind, owner_id FROM chats WHERE id = ?").bind(chat_id).fetch_one(db).await?;
    if kind != "group" {
        return Err(ApiError::bad_request("A direct chat can't be changed."));
    }
    if who.kind != MemberType::Person {
        return Err(ApiError::forbidden("Only people can change a group."));
    }
    Ok(owner)
}

/// The name and work style are for the person who made the group.
async fn require_group_owner(db: &mut SqliteConnection, chat_id: &str, who: &MemberRef) -> ApiResult<()> {
    if group_owner(db, chat_id, who).await? == who.id {
        Ok(())
    } else {
        Err(ApiError::forbidden("Only the group's owner can change it."))
    }
}

pub async fn members(db: &mut SqliteConnection, chat_id: &str) -> ApiResult<Vec<Member>> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT m.member_type, m.member_id, COALESCE(a.name, p.name, '') FROM members m \
         LEFT JOIN agents a ON m.member_type = 'agent' AND a.id = m.member_id \
         LEFT JOIN accounts p ON m.member_type = 'person' AND p.id = m.member_id \
         WHERE m.chat_id = ? ORDER BY m.member_type DESC, m.joined_at, m.member_id",
    )
    .bind(chat_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(kind, id, name)| Member { kind: member_type(&kind), id, name }).collect())
}

async fn load(db: &mut SqliteConnection, chat_id: &str, who: &MemberRef) -> ApiResult<Chat> {
    require_access(&mut *db, chat_id, who).await?;
    let (kind, name, owner_id, style, created_at): (String, Option<String>, String, String, i64) =
        sqlx::query_as("SELECT kind, name, owner_id, style, created_at FROM chats WHERE id = ?")
            .bind(chat_id)
            .fetch_one(&mut *db)
            .await?;
    let read_seq: i64 = sqlx::query_scalar(
        "SELECT COALESCE((SELECT seq FROM reads WHERE chat_id = ? AND member_type = ? AND member_id = ?), 0)",
    )
    .bind(chat_id)
    .bind(who.kind.as_str())
    .bind(&who.id)
    .fetch_one(&mut *db)
    .await?;
    let unread: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM messages WHERE chat_id = ? AND seq > ? AND recalled_at IS NULL \
         AND NOT (sender_type = ? AND sender_id = ?)",
    )
    .bind(chat_id)
    .bind(read_seq)
    .bind(who.kind.as_str())
    .bind(&who.id)
    .fetch_one(&mut *db)
    .await?;
    Ok(Chat {
        id: chat_id.to_owned(),
        kind: chat_kind(&kind),
        name,
        owner_id,
        style: parse_style(&style)?,
        members: members(&mut *db, chat_id).await?,
        last_message: messages::last(&mut *db, chat_id).await?,
        unread,
        read_seq,
        open_requests: work::open(db, chat_id).await?,
        created_at,
    })
}

pub fn chat_kind(stored: &str) -> ChatKind {
    if stored == "group" { ChatKind::Group } else { ChatKind::Direct }
}

/// The account an active agent belongs to.
async fn agent_owner(db: &mut SqliteConnection, agent_id: &str) -> ApiResult<Option<String>> {
    Ok(sqlx::query_scalar("SELECT account_id FROM agents WHERE id = ? AND removed_at IS NULL")
        .bind(agent_id)
        .fetch_optional(db)
        .await?)
}

/// A person can bring in their own agents, their friends, and the agents of a
/// friend who is in the group too, so owners always see what their agents see.
async fn check_wanted(
    db: &mut SqliteConnection,
    account_id: &str,
    wanted: &[MemberRef],
    people: &[String],
) -> ApiResult<()> {
    for member in wanted {
        let allowed = match member.kind {
            MemberType::Person => friends::are_friends(&mut *db, account_id, &member.id).await?,
            MemberType::Agent => match agent_owner(&mut *db, &member.id).await? {
                Some(owner) if owner == account_id => true,
                Some(owner) => {
                    people.contains(&owner)
                        && friends::are_friends(&mut *db, account_id, &owner).await?
                        && !is_blocked(&mut *db, account_id, &member.id).await?
                }
                None => false,
            },
        };
        if !allowed {
            return Err(ApiError::not_found(if member.kind == MemberType::Agent { "Agent" } else { "Friend" }));
        }
    }
    Ok(())
}

async fn is_blocked(db: &mut SqliteConnection, account_id: &str, agent_id: &str) -> ApiResult<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM blocks WHERE account_id = ? AND target_type = 'agent' AND target_id = ?)",
    )
    .bind(account_id)
    .bind(agent_id)
    .fetch_one(db)
    .await?)
}

fn people_in<'a>(members: impl IntoIterator<Item = &'a MemberRef>) -> Vec<String> {
    members.into_iter().filter(|m| m.kind == MemberType::Person).map(|m| m.id.clone()).collect()
}

async fn add_member(db: &mut SqliteConnection, chat_id: &str, member: &MemberRef) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO members (chat_id, member_type, member_id, joined_at) VALUES (?, ?, ?, ?) ON CONFLICT DO NOTHING",
    )
    .bind(chat_id)
    .bind(member.kind.as_str())
    .bind(&member.id)
    .bind(now_ms())
    .execute(db)
    .await?;
    Ok(())
}

pub async fn create(
    State(state): State<AppState>,
    who: Principal,
    Body(input): Body<CreateChat>,
) -> ApiResult<(StatusCode, Json<Chat>)> {
    let me = who.member("chats:write")?;
    let mut others = input.members;
    others.sort();
    others.dedup();
    others.retain(|member| *member != me);

    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    let account_id = match me.kind {
        MemberType::Person => me.id.clone(),
        MemberType::Agent => {
            sqlx::query_scalar("SELECT account_id FROM agents WHERE id = ?").bind(&me.id).fetch_one(&mut *tx).await?
        }
    };

    let (kind, name, direct_key, everyone) = match input.kind {
        ChatKind::Direct => {
            let mut pair = others;
            let has_person = pair.iter().any(|m| m.kind == MemberType::Person);
            match (me.kind, pair.len()) {
                // An agent can write to its owner, or to another agent of the same owner.
                (MemberType::Agent, 1) if has_person => {
                    if pair[0].id != account_id {
                        return Err(ApiError::not_found("Person"));
                    }
                }
                (_, 1) => check_wanted(&mut tx, &account_id, &pair, &[]).await?,
                // A chat between two of my agents, which I watch.
                (MemberType::Person, 2) if !has_person => check_wanted(&mut tx, &account_id, &pair, &[]).await?,
                _ => return Err(ApiError::bad_request("A direct chat has two members.")),
            }
            if pair.len() == 1 {
                pair.push(me.clone());
            }
            pair.sort();
            let key = pair.iter().map(|m| format!("{}:{}", m.kind.as_str(), m.id)).collect::<Vec<_>>().join("|");
            let existing: Option<String> = sqlx::query_scalar("SELECT id FROM chats WHERE direct_key = ?")
                .bind(&key)
                .fetch_optional(&mut *tx)
                .await?;
            if let Some(id) = existing {
                return Ok((StatusCode::OK, Json(load(&mut tx, &id, &me).await?)));
            }
            ("direct", None, Some(key), pair)
        }
        ChatKind::Group => {
            if me.kind == MemberType::Agent {
                return Err(ApiError::forbidden("Only people can create groups."));
            }
            let name = clean_name(input.name.as_deref().unwrap_or(""))?;
            check_wanted(&mut tx, &account_id, &others, &people_in(&others)).await?;
            let mut everyone = others;
            everyone.push(me.clone());
            if everyone.len() > GROUP_MAX {
                return Err(ApiError::bad_request(format!("A group can have at most {GROUP_MAX} members.")));
            }
            ("group", Some(name), None, everyone)
        }
    };

    let id = new_id();
    sqlx::query(
        "INSERT INTO chats (id, kind, name, owner_id, direct_key, style, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(kind)
    .bind(name)
    .bind(&account_id)
    .bind(direct_key)
    .bind(write_style(&Style::default())?)
    .bind(now_ms())
    .execute(&mut *tx)
    .await?;
    for member in &everyone {
        add_member(&mut tx, &id, member).await?;
    }
    let chat = load(&mut tx, &id, &me).await?;
    let people = audience(&mut tx, &id).await?;
    tx.commit().await?;
    state.bus.event(people, vec![], &Event::Chat { chat_id: id });
    Ok((StatusCode::CREATED, Json(chat)))
}

pub async fn list(State(state): State<AppState>, who: Principal) -> ApiResult<Json<Vec<Chat>>> {
    let me = who.member("chats:read")?;
    let mut db = state.db.acquire().await?;
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT c.id FROM chats c WHERE \
           EXISTS (SELECT 1 FROM members m WHERE m.chat_id = c.id AND m.member_type = ?1 AND m.member_id = ?2) \
           OR (?1 = 'person' \
             AND NOT EXISTS (SELECT 1 FROM members m WHERE m.chat_id = c.id AND m.member_type = 'person') \
             AND EXISTS (SELECT 1 FROM members m JOIN agents a ON a.id = m.member_id \
                         WHERE m.chat_id = c.id AND a.account_id = ?2)) \
         ORDER BY (SELECT COALESCE(MAX(seq), 0) FROM messages WHERE chat_id = c.id) DESC, c.created_at DESC, c.id",
    )
    .bind(me.kind.as_str())
    .bind(&me.id)
    .fetch_all(&mut *db)
    .await?;
    let mut chats = Vec::with_capacity(ids.len());
    for id in &ids {
        chats.push(load(&mut db, id, &me).await?);
    }
    Ok(Json(chats))
}

pub async fn get(State(state): State<AppState>, who: Principal, Path(id): Path<String>) -> ApiResult<Json<Chat>> {
    let me = who.member("chats:read")?;
    Ok(Json(load(&mut *state.db.acquire().await?, &id, &me).await?))
}

pub async fn update(
    State(state): State<AppState>,
    who: Principal,
    Path(id): Path<String>,
    Body(input): Body<UpdateChat>,
) -> ApiResult<Json<Chat>> {
    let me = who.member("chats:write")?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    require_group_owner(&mut tx, &id, &me).await?;
    if let Some(name) = input.name {
        sqlx::query("UPDATE chats SET name = ? WHERE id = ?")
            .bind(clean_name(&name)?)
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(mut style) = input.style {
        check_style(&mut style, &members(&mut tx, &id).await?)?;
        sqlx::query("UPDATE chats SET style = ? WHERE id = ?")
            .bind(write_style(&style)?)
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    }
    finish_change(state, tx, &id, &me).await
}

fn check_style(style: &mut Style, members: &[Member]) -> ApiResult<()> {
    if let Style::Custom { instructions } = style {
        *instructions = clean_text(instructions, INSTRUCTIONS_MAX, "Instructions")?;
    }
    let needed = styles::required_agents(style);
    let mut unique = needed.clone();
    unique.sort_unstable();
    unique.dedup();
    if unique.len() != needed.len() {
        return Err(ApiError::bad_request("Each agent can have only one part in a work style."));
    }
    if matches!(&*style, Style::Relay { order } if order.is_empty()) {
        return Err(ApiError::bad_request("Choose at least one agent for the relay."));
    }
    let in_group = |id: &&str| members.iter().any(|m| m.kind == MemberType::Agent && m.id == **id);
    if !needed.iter().all(in_group) {
        return Err(ApiError::bad_request("Every agent in a work style must be in the group."));
    }
    Ok(())
}

/// Save a group change, tell everyone who sees the group, and return it.
async fn finish_change(
    state: AppState,
    mut tx: sqlx::Transaction<'static, sqlx::Sqlite>,
    id: &str,
    me: &MemberRef,
) -> ApiResult<Json<Chat>> {
    let chat = load(&mut tx, id, me).await?;
    let people = audience(&mut tx, id).await?;
    tx.commit().await?;
    state.bus.event(people, vec![], &Event::Chat { chat_id: id.to_owned() });
    Ok(Json(chat))
}

pub async fn add_members(
    State(state): State<AppState>,
    who: Principal,
    Path(id): Path<String>,
    Body(input): Body<AddMembers>,
) -> ApiResult<Json<Chat>> {
    let me = who.member("chats:write")?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    // The owner brings in friends. Every other person can bring their own agents.
    let people = if group_owner(&mut tx, &id, &me).await? == me.id {
        let mut people = audience(&mut tx, &id).await?;
        people.extend(people_in(&input.members));
        people
    } else if input.members.iter().any(|m| m.kind == MemberType::Person) {
        return Err(ApiError::forbidden("Only the group's owner can add people."));
    } else {
        vec![]
    };
    check_wanted(&mut tx, &me.id, &input.members, &people).await?;
    for member in &input.members {
        add_member(&mut tx, &id, member).await?;
    }
    if members(&mut tx, &id).await?.len() > GROUP_MAX {
        return Err(ApiError::bad_request(format!("A group can have at most {GROUP_MAX} members.")));
    }
    finish_change(state, tx, &id, &me).await
}

/// The owner can remove anyone. Others can leave, or take out their own agents.
pub async fn remove_member(
    State(state): State<AppState>,
    who: Principal,
    Path((id, kind, member_id)): Path<(String, MemberType, String)>,
) -> ApiResult<StatusCode> {
    let me = who.member("chats:write")?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    let owner = group_owner(&mut tx, &id, &me).await?;
    if kind == MemberType::Person && member_id == owner {
        return Err(ApiError::bad_request("The owner can't leave their own group."));
    }
    let own = match kind {
        MemberType::Person => member_id == me.id,
        MemberType::Agent => agent_owner(&mut tx, &member_id).await?.as_ref() == Some(&me.id),
    };
    if owner != me.id && !own {
        return Err(ApiError::forbidden("Only the group's owner can remove other members."));
    }
    let mut tell = audience(&mut tx, &id).await?;
    if !take_out(&mut tx, &id, kind, &member_id).await? {
        return Err(ApiError::not_found("Member"));
    }
    if kind == MemberType::Person {
        // Their agents go with them.
        let agents: Vec<String> = sqlx::query_scalar(
            "SELECT m.member_id FROM members m JOIN agents a ON a.id = m.member_id \
             WHERE m.chat_id = ? AND m.member_type = 'agent' AND a.account_id = ?",
        )
        .bind(&id)
        .bind(&member_id)
        .fetch_all(&mut *tx)
        .await?;
        for agent in agents {
            take_out(&mut tx, &id, MemberType::Agent, &agent).await?;
        }
    }
    tell.dedup();
    tx.commit().await?;
    state.bus.event(tell, vec![], &Event::Chat { chat_id: id });
    Ok(StatusCode::NO_CONTENT)
}

/// Remove one member, along with their part in the work style, tasks and inbox.
async fn take_out(db: &mut SqliteConnection, chat_id: &str, kind: MemberType, id: &str) -> ApiResult<bool> {
    let removed = sqlx::query("DELETE FROM members WHERE chat_id = ? AND member_type = ? AND member_id = ?")
        .bind(chat_id)
        .bind(kind.as_str())
        .bind(id)
        .execute(&mut *db)
        .await?
        .rows_affected();
    if removed == 0 {
        return Ok(false);
    }
    sqlx::query(
        "UPDATE tasks SET assignee_type = NULL, assignee_id = NULL, version = version + 1 \
         WHERE chat_id = ? AND assignee_type = ? AND assignee_id = ?",
    )
    .bind(chat_id)
    .bind(kind.as_str())
    .bind(id)
    .execute(&mut *db)
    .await?;
    if kind == MemberType::Agent {
        forget_agent(db, chat_id, id).await?;
    }
    Ok(true)
}

/// Drop an agent from the group's work style and from its unread inbox.
async fn forget_agent(db: &mut SqliteConnection, chat_id: &str, agent_id: &str) -> ApiResult<()> {
    let stored: String =
        sqlx::query_scalar("SELECT style FROM chats WHERE id = ?").bind(chat_id).fetch_one(&mut *db).await?;
    let style = styles::without_agent(parse_style(&stored)?, agent_id);
    sqlx::query("UPDATE chats SET style = ? WHERE id = ?")
        .bind(write_style(&style)?)
        .bind(chat_id)
        .execute(&mut *db)
        .await?;
    sqlx::query(
        "DELETE FROM deliveries WHERE agent_id = ? AND message_seq IN (SELECT seq FROM messages WHERE chat_id = ?)",
    )
    .bind(agent_id)
    .bind(chat_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Take a removed agent out of every group. Its direct chats stay readable.
pub async fn leave_all_groups(db: &mut SqliteConnection, agent_id: &str) -> ApiResult<()> {
    let groups: Vec<String> = sqlx::query_scalar(
        "SELECT c.id FROM chats c JOIN members m ON m.chat_id = c.id \
         WHERE c.kind = 'group' AND m.member_type = 'agent' AND m.member_id = ?",
    )
    .bind(agent_id)
    .fetch_all(&mut *db)
    .await?;
    for chat_id in groups {
        take_out(&mut *db, &chat_id, MemberType::Agent, agent_id).await?;
    }
    Ok(())
}
