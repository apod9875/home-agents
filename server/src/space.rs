//! What a chat keeps beside its messages: notes, links and tasks. Every member can
//! read and change them.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use ha_protocol::{CreateNote, CreateTask, Event, Member, MemberRef, Note, Task, TaskStatus, UpdateNote, UpdateTask};
use sqlx::SqliteConnection;

use crate::{
    AppState,
    auth::Principal,
    chats, clean_text,
    error::{ApiError, ApiResult, Body},
    new_id, now_ms,
};

const TITLE_MAX: usize = 200;
const BODY_MAX: usize = 50_000;
const URL_MAX: usize = 2000;
const PER_CHAT_MAX: i64 = 1000;

fn clean_title(input: &str) -> ApiResult<String> {
    let title = clean_text(input, TITLE_MAX, "A title")?;
    if title.is_empty() || title.chars().any(char::is_control) {
        return Err(ApiError::bad_request("Write a title on one line."));
    }
    Ok(title)
}

/// Only web addresses, so opening a link can never start something else.
fn clean_url(input: &str) -> ApiResult<String> {
    let url = clean_text(input, URL_MAX, "A link")?;
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    if rest.is_none_or(|r| r.is_empty() || r.starts_with('/')) || url.chars().any(|c| c.is_whitespace()) {
        return Err(ApiError::bad_request("A link must start with http:// or https://."));
    }
    Ok(url)
}

fn full() -> ApiError {
    ApiError::new(
        StatusCode::CONFLICT,
        "too_many",
        format!("A chat can hold {PER_CHAT_MAX} of these. Delete some first."),
    )
}

/// Nothing matched the id and version: it is gone, or someone changed it first.
fn missed(exists: bool, what: &str) -> ApiError {
    if exists {
        ApiError::new(StatusCode::CONFLICT, "changed", "Someone else changed this. Load it again first.")
    } else {
        ApiError::not_found(what)
    }
}

async fn announce(state: &AppState, db: &mut SqliteConnection, chat_id: &str) -> ApiResult<()> {
    let people = chats::audience(db, chat_id).await?;
    state.bus.event(people, vec![], &Event::Space { chat_id: chat_id.to_owned() });
    Ok(())
}

#[derive(sqlx::FromRow)]
struct NoteRow {
    id: String,
    chat_id: String,
    title: String,
    body: String,
    url: Option<String>,
    author_type: String,
    author_id: String,
    author_name: String,
    version: i64,
    created_at: i64,
    updated_at: i64,
}

impl From<NoteRow> for Note {
    fn from(row: NoteRow) -> Self {
        Self {
            id: row.id,
            chat_id: row.chat_id,
            title: row.title,
            body: row.body,
            url: row.url,
            author: Member { kind: chats::member_type(&row.author_type), id: row.author_id, name: row.author_name },
            version: row.version,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

macro_rules! select_notes {
    ($rest:literal) => {
        concat!(
            "SELECT n.*, COALESCE(a.name, p.name, '') AS author_name FROM notes n ",
            "LEFT JOIN agents a ON n.author_type = 'agent' AND a.id = n.author_id ",
            "LEFT JOIN accounts p ON n.author_type = 'person' AND p.id = n.author_id ",
            $rest
        )
    };
}

async fn load_note(db: &mut SqliteConnection, id: &str) -> ApiResult<Note> {
    let row: Option<NoteRow> = sqlx::query_as(select_notes!("WHERE n.id = ?")).bind(id).fetch_optional(db).await?;
    Ok(row.ok_or_else(|| ApiError::not_found("Note"))?.into())
}

pub async fn list_notes(
    State(state): State<AppState>,
    who: Principal,
    Path(chat_id): Path<String>,
) -> ApiResult<Json<Vec<Note>>> {
    let me = who.member("chats:read")?;
    let mut db = state.db.acquire().await?;
    chats::require_access(&mut db, &chat_id, &me).await?;
    let rows: Vec<NoteRow> = sqlx::query_as(select_notes!("WHERE n.chat_id = ? ORDER BY n.updated_at DESC, n.id DESC"))
        .bind(&chat_id)
        .fetch_all(&mut *db)
        .await?;
    Ok(Json(rows.into_iter().map(Note::from).collect()))
}

pub async fn create_note(
    State(state): State<AppState>,
    who: Principal,
    Path(chat_id): Path<String>,
    Body(input): Body<CreateNote>,
) -> ApiResult<(StatusCode, Json<Note>)> {
    let me = who.member("chats:write")?;
    let title = clean_title(&input.title)?;
    let body = clean_text(&input.body, BODY_MAX, "A note")?;
    let url = input.url.as_deref().map(clean_url).transpose()?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    chats::require_access(&mut tx, &chat_id, &me).await?;
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM notes WHERE chat_id = ?").bind(&chat_id).fetch_one(&mut *tx).await?;
    if count >= PER_CHAT_MAX {
        return Err(full());
    }
    let (id, now) = (new_id(), now_ms());
    sqlx::query(
        "INSERT INTO notes (id, chat_id, title, body, url, author_type, author_id, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
    )
    .bind(&id)
    .bind(&chat_id)
    .bind(title)
    .bind(body)
    .bind(url)
    .bind(me.kind.as_str())
    .bind(&me.id)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    let note = load_note(&mut tx, &id).await?;
    tx.commit().await?;
    announce(&state, &mut *state.db.acquire().await?, &chat_id).await?;
    Ok((StatusCode::CREATED, Json(note)))
}

pub async fn update_note(
    State(state): State<AppState>,
    who: Principal,
    Path((chat_id, id)): Path<(String, String)>,
    Body(input): Body<UpdateNote>,
) -> ApiResult<Json<Note>> {
    let me = who.member("chats:write")?;
    let title = input.title.as_deref().map(clean_title).transpose()?;
    let body = input.body.as_deref().map(|text| clean_text(text, BODY_MAX, "A note")).transpose()?;
    // An empty link takes the link away.
    let url =
        input.url.as_deref().map(|url| if url.is_empty() { Ok(String::new()) } else { clean_url(url) }).transpose()?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    chats::require_access(&mut tx, &chat_id, &me).await?;
    let changed = sqlx::query(
        "UPDATE notes SET title = COALESCE(?, title), body = COALESCE(?, body), url = NULLIF(COALESCE(?, url), ''), \
         version = version + 1, updated_at = ? WHERE id = ? AND chat_id = ? AND version = ?",
    )
    .bind(title)
    .bind(body)
    .bind(url)
    .bind(now_ms())
    .bind(&id)
    .bind(&chat_id)
    .bind(input.version)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if changed == 0 {
        let exists = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM notes WHERE id = ? AND chat_id = ?)")
            .bind(&id)
            .bind(&chat_id)
            .fetch_one(&mut *tx)
            .await?;
        return Err(missed(exists, "Note"));
    }
    let note = load_note(&mut tx, &id).await?;
    tx.commit().await?;
    announce(&state, &mut *state.db.acquire().await?, &chat_id).await?;
    Ok(Json(note))
}

pub async fn delete_note(
    State(state): State<AppState>,
    who: Principal,
    Path((chat_id, id)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    let me = who.member("chats:write")?;
    let mut db = state.db.acquire().await?;
    chats::require_access(&mut db, &chat_id, &me).await?;
    let removed = sqlx::query("DELETE FROM notes WHERE id = ? AND chat_id = ?")
        .bind(&id)
        .bind(&chat_id)
        .execute(&mut *db)
        .await?
        .rows_affected();
    if removed == 0 {
        return Err(ApiError::not_found("Note"));
    }
    announce(&state, &mut db, &chat_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(sqlx::FromRow)]
struct TaskRow {
    id: String,
    chat_id: String,
    title: String,
    details: String,
    status: String,
    assignee_type: Option<String>,
    assignee_id: Option<String>,
    assignee_name: String,
    author_type: String,
    author_id: String,
    author_name: String,
    version: i64,
    created_at: i64,
    updated_at: i64,
}

impl From<TaskRow> for Task {
    fn from(row: TaskRow) -> Self {
        Self {
            id: row.id,
            chat_id: row.chat_id,
            title: row.title,
            details: row.details,
            status: match row.status.as_str() {
                "doing" => TaskStatus::Doing,
                "done" => TaskStatus::Done,
                _ => TaskStatus::Todo,
            },
            assignee: row.assignee_type.zip(row.assignee_id).map(|(kind, id)| Member {
                kind: chats::member_type(&kind),
                id,
                name: row.assignee_name,
            }),
            author: Member { kind: chats::member_type(&row.author_type), id: row.author_id, name: row.author_name },
            version: row.version,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

macro_rules! select_tasks {
    ($rest:literal) => {
        concat!(
            "SELECT t.*, COALESCE(a.name, p.name, '') AS author_name, COALESCE(x.name, y.name, '') AS assignee_name ",
            "FROM tasks t LEFT JOIN agents a ON t.author_type = 'agent' AND a.id = t.author_id ",
            "LEFT JOIN accounts p ON t.author_type = 'person' AND p.id = t.author_id ",
            "LEFT JOIN agents x ON t.assignee_type = 'agent' AND x.id = t.assignee_id ",
            "LEFT JOIN accounts y ON t.assignee_type = 'person' AND y.id = t.assignee_id ",
            $rest
        )
    };
}

async fn load_task(db: &mut SqliteConnection, id: &str) -> ApiResult<Task> {
    let row: Option<TaskRow> = sqlx::query_as(select_tasks!("WHERE t.id = ?")).bind(id).fetch_optional(db).await?;
    Ok(row.ok_or_else(|| ApiError::not_found("Task"))?.into())
}

async fn check_assignee(db: &mut SqliteConnection, chat_id: &str, assignee: Option<&MemberRef>) -> ApiResult<()> {
    let Some(assignee) = assignee else { return Ok(()) };
    let members = chats::members(db, chat_id).await?;
    if members.iter().any(|m| m.kind == assignee.kind && m.id == assignee.id) {
        Ok(())
    } else {
        Err(ApiError::bad_request("A task can only be given to a member of the chat."))
    }
}

pub async fn list_tasks(
    State(state): State<AppState>,
    who: Principal,
    Path(chat_id): Path<String>,
) -> ApiResult<Json<Vec<Task>>> {
    let me = who.member("chats:read")?;
    let mut db = state.db.acquire().await?;
    chats::require_access(&mut db, &chat_id, &me).await?;
    let rows: Vec<TaskRow> = sqlx::query_as(select_tasks!("WHERE t.chat_id = ? ORDER BY t.created_at, t.id"))
        .bind(&chat_id)
        .fetch_all(&mut *db)
        .await?;
    Ok(Json(rows.into_iter().map(Task::from).collect()))
}

pub async fn create_task(
    State(state): State<AppState>,
    who: Principal,
    Path(chat_id): Path<String>,
    Body(input): Body<CreateTask>,
) -> ApiResult<(StatusCode, Json<Task>)> {
    let me = who.member("chats:write")?;
    let title = clean_title(&input.title)?;
    let details = clean_text(&input.details, BODY_MAX, "Details")?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    chats::require_access(&mut tx, &chat_id, &me).await?;
    check_assignee(&mut tx, &chat_id, input.assignee.as_ref()).await?;
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE chat_id = ?").bind(&chat_id).fetch_one(&mut *tx).await?;
    if count >= PER_CHAT_MAX {
        return Err(full());
    }
    let (id, now) = (new_id(), now_ms());
    sqlx::query(
        "INSERT INTO tasks (id, chat_id, title, details, status, assignee_type, assignee_id, author_type, author_id, \
         created_at, updated_at) VALUES (?1, ?2, ?3, ?4, 'todo', ?5, ?6, ?7, ?8, ?9, ?9)",
    )
    .bind(&id)
    .bind(&chat_id)
    .bind(title)
    .bind(details)
    .bind(input.assignee.as_ref().map(|m| m.kind.as_str()))
    .bind(input.assignee.as_ref().map(|m| m.id.as_str()))
    .bind(me.kind.as_str())
    .bind(&me.id)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    let task = load_task(&mut tx, &id).await?;
    tx.commit().await?;
    announce(&state, &mut *state.db.acquire().await?, &chat_id).await?;
    Ok((StatusCode::CREATED, Json(task)))
}

pub async fn update_task(
    State(state): State<AppState>,
    who: Principal,
    Path((chat_id, id)): Path<(String, String)>,
    Body(input): Body<UpdateTask>,
) -> ApiResult<Json<Task>> {
    let me = who.member("chats:write")?;
    let title = input.title.as_deref().map(clean_title).transpose()?;
    let details = input.details.as_deref().map(|text| clean_text(text, BODY_MAX, "Details")).transpose()?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    chats::require_access(&mut tx, &chat_id, &me).await?;
    // An absent assignee leaves it as it is. null takes the task from everyone.
    let reassign = input.assignee.is_some();
    let assignee = input.assignee.flatten();
    check_assignee(&mut tx, &chat_id, assignee.as_ref()).await?;
    let changed = sqlx::query(
        "UPDATE tasks SET title = COALESCE(?1, title), details = COALESCE(?2, details), \
         status = COALESCE(?3, status), assignee_type = CASE WHEN ?4 THEN ?5 ELSE assignee_type END, \
         assignee_id = CASE WHEN ?4 THEN ?6 ELSE assignee_id END, version = version + 1, updated_at = ?7 \
         WHERE id = ?8 AND chat_id = ?9 AND version = ?10",
    )
    .bind(title)
    .bind(details)
    .bind(input.status.map(TaskStatus::as_str))
    .bind(reassign)
    .bind(assignee.as_ref().map(|m| m.kind.as_str()))
    .bind(assignee.as_ref().map(|m| m.id.as_str()))
    .bind(now_ms())
    .bind(&id)
    .bind(&chat_id)
    .bind(input.version)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if changed == 0 {
        let exists = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM tasks WHERE id = ? AND chat_id = ?)")
            .bind(&id)
            .bind(&chat_id)
            .fetch_one(&mut *tx)
            .await?;
        return Err(missed(exists, "Task"));
    }
    let task = load_task(&mut tx, &id).await?;
    tx.commit().await?;
    announce(&state, &mut *state.db.acquire().await?, &chat_id).await?;
    Ok(Json(task))
}

pub async fn delete_task(
    State(state): State<AppState>,
    who: Principal,
    Path((chat_id, id)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    let me = who.member("chats:write")?;
    let mut db = state.db.acquire().await?;
    chats::require_access(&mut db, &chat_id, &me).await?;
    let removed = sqlx::query("DELETE FROM tasks WHERE id = ? AND chat_id = ?")
        .bind(&id)
        .bind(&chat_id)
        .execute(&mut *db)
        .await?
        .rows_affected();
    if removed == 0 {
        return Err(ApiError::not_found("Task"));
    }
    announce(&state, &mut db, &chat_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_links_are_kept() {
        for good in ["https://example.com/a?b=c", "http://192.168.1.4:3000"] {
            assert_eq!(clean_url(&format!(" {good} ")).unwrap(), good);
        }
        for bad in ["", "javascript:alert(1)", "file:///etc/passwd", "https://", "https:///x", "https://a b"] {
            assert!(clean_url(bad).is_err(), "{bad}");
        }
    }
}
