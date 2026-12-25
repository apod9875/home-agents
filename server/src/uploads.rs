//! Attachments and the files a chat shares.

use std::path::PathBuf;

use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State, rejection::BytesRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use ha_protocol::{AddFile, Attachment, Event, Member, MemberRef, MemberType, SharedFile};
use serde::Deserialize;
use sqlx::SqliteConnection;

use crate::{
    AppState,
    auth::Principal,
    chats,
    error::{ApiError, ApiResult, Body},
    images::{self, Checked},
    new_id, now_ms,
};

pub const PER_MESSAGE_MAX: usize = 10;
const NAME_MAX: usize = 120;
const UNSHARED_MS: i64 = 24 * 60 * 60 * 1000;
const OTHER: &str = "application/octet-stream";

#[derive(Deserialize)]
pub struct UploadQuery {
    #[serde(default)]
    name: String,
}

fn stored_at(state: &AppState, id: &str) -> PathBuf {
    state.files.join(id)
}

/// A plain file name: no folders, no control characters.
fn clean_file_name(input: &str) -> String {
    let last = input.rsplit(['/', '\\']).next().unwrap_or_default();
    let name: String = last.chars().filter(|c| !c.is_control()).take(NAME_MAX).collect();
    let name = name.trim().trim_start_matches('.');
    if name.is_empty() { "file".into() } else { name.to_owned() }
}

/// The type a sender claims is kept only as a label, and never for images.
fn clean_mime(headers: &HeaderMap) -> String {
    let claimed = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or(OTHER);
    let claimed = claimed.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
    let is_part = |part: &str| {
        !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'+' | b'_'))
    };
    match claimed.split_once('/') {
        Some((kind, rest)) if kind != "image" && is_part(kind) && is_part(rest) && claimed.len() <= 100 => claimed,
        _ => OTHER.into(),
    }
}

pub async fn upload(
    State(state): State<AppState>,
    who: Principal,
    Query(query): Query<UploadQuery>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<(StatusCode, Json<Attachment>)> {
    let me = who.member("chats:write")?;
    state.message_limit.check(&format!("upload:{}", me.id))?;
    let too_large = || {
        let megabytes = state.upload_max / 1_000_000;
        ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, "too_large", format!("A file can have at most {megabytes} MB."))
    };
    let body = body.map_err(|rejection| match rejection.status() {
        StatusCode::PAYLOAD_TOO_LARGE => too_large(),
        status => ApiError::new(status, "bad_request", rejection.body_text()),
    })?;
    if body.is_empty() {
        return Err(ApiError::bad_request("The file is empty."));
    }
    let (mime, bytes) = match images::check(&body) {
        Checked::Image { mime, bytes } => (mime.to_owned(), bytes),
        Checked::Other => (clean_mime(&headers), body.to_vec()),
        Checked::Refused => {
            return Err(ApiError::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "image_format",
                "Send this image as JPEG, PNG or WebP. Its location data can't be removed in this format.",
            ));
        }
    };
    let size = i64::try_from(bytes.len()).map_err(|_| too_large())?;
    let name = clean_file_name(&query.name);
    let (id, now) = (new_id(), now_ms());

    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    let account_id = match me.kind {
        MemberType::Person => me.id.clone(),
        MemberType::Agent => {
            sqlx::query_scalar("SELECT account_id FROM agents WHERE id = ?").bind(&me.id).fetch_one(&mut *tx).await?
        }
    };
    let used: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(size), 0) FROM uploads WHERE account_id = ?")
        .bind(&account_id)
        .fetch_one(&mut *tx)
        .await?;
    if used + size > state.storage_max {
        return Err(ApiError::new(
            StatusCode::INSUFFICIENT_STORAGE,
            "storage_full",
            "Your storage is full. Delete some shared files first.",
        ));
    }
    sqlx::query(
        "INSERT INTO uploads (id, account_id, owner_type, owner_id, name, mime, size, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&account_id)
    .bind(me.kind.as_str())
    .bind(&me.id)
    .bind(&name)
    .bind(&mime)
    .bind(size)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    // The file first, so a saved row always has its bytes.
    let path = stored_at(&state, &id);
    tokio::fs::write(&path, bytes).await.map_err(|error| ApiError::internal(&error))?;
    if let Err(error) = tx.commit().await {
        remove_bytes(&state, &[id]).await;
        return Err(error.into());
    }
    Ok((StatusCode::CREATED, Json(Attachment { id, name, mime, size })))
}

pub async fn remove_bytes(state: &AppState, ids: &[String]) {
    for id in ids {
        if let Err(error) = tokio::fs::remove_file(stored_at(state, id)).await {
            tracing::warn!(%error, %id, "stored file could not be removed");
        }
    }
}

/// Put the sender's own unshared uploads into a chat, in the given order.
pub async fn share(
    db: &mut SqliteConnection,
    owner: &MemberRef,
    chat_id: &str,
    message_seq: Option<i64>,
    ids: &[String],
) -> ApiResult<()> {
    for (position, id) in (0_i64..).zip(ids) {
        let claimed = sqlx::query(
            "UPDATE uploads SET chat_id = ?, message_seq = ?, position = ? \
             WHERE id = ? AND owner_type = ? AND owner_id = ? AND chat_id IS NULL",
        )
        .bind(chat_id)
        .bind(message_seq)
        .bind(position)
        .bind(id)
        .bind(owner.kind.as_str())
        .bind(&owner.id)
        .execute(&mut *db)
        .await?
        .rows_affected();
        if claimed == 0 {
            return Err(ApiError::not_found("Attachment"));
        }
    }
    Ok(())
}

pub async fn download(State(state): State<AppState>, who: Principal, Path(id): Path<String>) -> ApiResult<Response> {
    let me = who.member("chats:read")?;
    let mut db = state.db.acquire().await?;
    let missing = || ApiError::not_found("File");
    let (owner_type, owner_id, chat_id, name, mime): (String, String, Option<String>, String, String) =
        sqlx::query_as("SELECT owner_type, owner_id, chat_id, name, mime FROM uploads WHERE id = ?")
            .bind(&id)
            .fetch_optional(&mut *db)
            .await?
            .ok_or_else(missing)?;
    match chat_id {
        Some(chat_id) => chats::require_access(&mut db, &chat_id, &me).await.map_err(|_| missing())?,
        None if owner_type == me.kind.as_str() && owner_id == me.id => {}
        None => return Err(missing()),
    }
    drop(db);
    // The id came from the database, so it can't point outside the folder.
    let bytes = tokio::fs::read(stored_at(&state, &id)).await.map_err(|error| ApiError::internal(&error))?;
    let encoded: String = crate::escape(&name);
    let disposition = HeaderValue::from_str(&format!("attachment; filename*=UTF-8''{encoded}"))
        .map_err(|error| ApiError::internal(&error))?;
    let mime = HeaderValue::from_str(&mime).unwrap_or(HeaderValue::from_static(OTHER));
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CONTENT_DISPOSITION, disposition),
            // A browser must never run a shared file as a page.
            (header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
            (header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("sandbox; default-src 'none'")),
            (header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=31536000, immutable")),
        ],
        bytes,
    )
        .into_response())
}

pub async fn list(
    State(state): State<AppState>,
    who: Principal,
    Path(chat_id): Path<String>,
) -> ApiResult<Json<Vec<SharedFile>>> {
    let me = who.member("chats:read")?;
    let mut db = state.db.acquire().await?;
    chats::require_access(&mut db, &chat_id, &me).await?;
    let rows: Vec<FileRow> = sqlx::query_as(
        "SELECT u.id, u.name, u.mime, u.size, u.owner_type, u.owner_id, COALESCE(a.name, p.name, '') AS owner_name, \
         u.created_at FROM uploads u \
         LEFT JOIN agents a ON u.owner_type = 'agent' AND a.id = u.owner_id \
         LEFT JOIN accounts p ON u.owner_type = 'person' AND p.id = u.owner_id \
         WHERE u.chat_id = ? ORDER BY u.created_at DESC, u.id DESC LIMIT 1000",
    )
    .bind(&chat_id)
    .fetch_all(&mut *db)
    .await?;
    Ok(Json(rows.into_iter().map(SharedFile::from).collect()))
}

#[derive(sqlx::FromRow)]
struct FileRow {
    id: String,
    name: String,
    mime: String,
    size: i64,
    owner_type: String,
    owner_id: String,
    owner_name: String,
    created_at: i64,
}

impl From<FileRow> for SharedFile {
    fn from(row: FileRow) -> Self {
        Self {
            file: Attachment { id: row.id, name: row.name, mime: row.mime, size: row.size },
            sender: Member { kind: chats::member_type(&row.owner_type), id: row.owner_id, name: row.owner_name },
            created_at: row.created_at,
        }
    }
}

/// Share an upload in the chat's files without sending a message.
pub async fn add(
    State(state): State<AppState>,
    who: Principal,
    Path(chat_id): Path<String>,
    Body(input): Body<AddFile>,
) -> ApiResult<StatusCode> {
    let me = who.member("chats:write")?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    chats::require_access(&mut tx, &chat_id, &me).await?;
    share(&mut tx, &me, &chat_id, None, &[input.upload_id]).await?;
    let people = chats::audience(&mut tx, &chat_id).await?;
    tx.commit().await?;
    state.bus.event(people, vec![], &Event::Space { chat_id });
    Ok(StatusCode::NO_CONTENT)
}

/// For whoever shared the file, and for the group's owner.
pub async fn remove(
    State(state): State<AppState>,
    who: Principal,
    Path((chat_id, id)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    let me = who.member("chats:write")?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    chats::require_access(&mut tx, &chat_id, &me).await?;
    let allowed: bool = sqlx::query_scalar(
        "SELECT (u.owner_type = ?1 AND u.owner_id = ?2) OR (?1 = 'person' AND c.owner_id = ?2) \
         FROM uploads u JOIN chats c ON c.id = u.chat_id WHERE u.id = ?3 AND u.chat_id = ?4",
    )
    .bind(me.kind.as_str())
    .bind(&me.id)
    .bind(&id)
    .bind(&chat_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("File"))?;
    if !allowed {
        return Err(ApiError::forbidden("Only the sender or the group's owner can delete a file."));
    }
    sqlx::query("DELETE FROM uploads WHERE id = ?").bind(&id).execute(&mut *tx).await?;
    let people = chats::audience(&mut tx, &chat_id).await?;
    tx.commit().await?;
    remove_bytes(&state, &[id]).await;
    state.bus.event(people, vec![], &Event::Space { chat_id });
    Ok(StatusCode::NO_CONTENT)
}

/// Forget uploads that were never shared.
pub async fn clean_up(state: &AppState) -> ApiResult<()> {
    let ids: Vec<String> =
        sqlx::query_scalar("DELETE FROM uploads WHERE chat_id IS NULL AND created_at < ? RETURNING id")
            .bind(now_ms() - UNSHARED_MS)
            .fetch_all(&state.db)
            .await?;
    remove_bytes(state, &ids).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_plain() {
        for (input, expected) in [
            ("photo.jpg", "photo.jpg"),
            ("../../etc/passwd", "passwd"),
            ("C:\\Users\\me\\plan.pdf", "plan.pdf"),
            (".env\n", "env"),
            ("تقرير.pdf", "تقرير.pdf"),
            ("..", "file"),
            ("", "file"),
        ] {
            assert_eq!(clean_file_name(input), expected);
        }
    }

    #[test]
    fn claimed_types_are_only_labels() {
        let mime = |value: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_str(value).unwrap());
            clean_mime(&headers)
        };
        assert_eq!(mime("Text/Plain; charset=utf-8"), "text/plain");
        for other in ["image/svg+xml", "image/png", "nonsense", "a/b/c", "/"] {
            assert_eq!(mime(other), OTHER, "{other}");
        }
    }
}
