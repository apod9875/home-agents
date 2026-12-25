//! The Home Agents server. It stores and delivers messages. It never calls an AI model.

mod accounts;
mod agents;
mod auth;
mod chats;
pub mod error;
mod friends;
mod images;
mod keys;
mod limit;
mod live;
mod mcp;
mod messages;
mod secret;
mod space;
mod styles;
mod uploads;
mod wake;
mod work;

use std::{
    error::Error,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{StatusCode, header::CONTENT_TYPE},
    routing::{delete, get, patch, post, put},
};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};

pub use friends::read_reports;

use crate::{
    error::{ApiError, ApiResult},
    limit::Limiter,
};

const NAME_MAX: usize = 60;
/// Written by `server/tests/openapi.rs`.
const API: &str = include_str!("../../api/openapi.json");

#[derive(Debug, Clone)]
pub struct Config {
    pub database: PathBuf,
    /// Address agents and apps reach the server at, without a trailing slash.
    pub public_url: String,
    /// New accounts allowed per network address per hour.
    pub accounts_per_hour: u32,
    /// Code and recovery key attempts allowed per network address per 10 minutes.
    pub code_attempts: u32,
    /// Messages one sender may post in one chat per minute.
    pub messages_per_minute: u32,
    /// Requests one credential may make per minute.
    pub requests_per_minute: u32,
    /// Agent messages in a row, without a person speaking, before agents pause.
    pub max_agent_turns: i64,
    /// Folder for uploaded files.
    pub files: PathBuf,
    /// Largest upload, in bytes.
    pub upload_max: usize,
    /// All uploads of one account together, in bytes.
    pub storage_max: i64,
    /// Let webhooks call plain HTTP and addresses inside this server's network.
    pub allow_private_webhooks: bool,
    /// Wait before the second try of a webhook. Later tries wait longer.
    pub webhook_retry: Duration,
    /// How often due check-ins and forgotten uploads are looked for.
    pub housekeeping: Duration,
}

impl Config {
    pub fn new(database: PathBuf, public_url: String) -> Self {
        Self {
            files: database.with_file_name("files"),
            database,
            public_url,
            accounts_per_hour: 20,
            code_attempts: 30,
            messages_per_minute: 60,
            requests_per_minute: 600,
            max_agent_turns: 20,
            upload_max: 25_000_000,
            storage_max: 2_000_000_000,
            allow_private_webhooks: false,
            webhook_retry: Duration::from_secs(2),
            housekeeping: Duration::from_secs(30),
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    db: SqlitePool,
    public_url: Arc<str>,
    account_limit: Arc<Limiter>,
    code_limit: Arc<Limiter>,
    message_limit: Arc<Limiter>,
    request_limit: Arc<Limiter>,
    max_agent_turns: i64,
    bus: live::Bus,
    files: Arc<Path>,
    upload_max: usize,
    storage_max: i64,
    allow_private_webhooks: bool,
    webhooks: reqwest::Client,
    webhook_retry: Duration,
}

/// Open the database, bring its schema up to date and build the routes.
pub async fn build(config: Config) -> Result<Router, Box<dyn Error + Send + Sync>> {
    tokio::fs::create_dir_all(&config.files).await?;
    let options = SqliteConnectOptions::new()
        .filename(&config.database)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5));
    let db = SqlitePoolOptions::new().max_connections(8).connect_with(options).await?;
    sqlx::migrate!("./migrations").run(&db).await?;

    let state = AppState {
        db,
        public_url: config.public_url.trim_end_matches('/').into(),
        account_limit: Arc::new(Limiter::new(config.accounts_per_hour, Duration::from_secs(3600))),
        code_limit: Arc::new(Limiter::new(config.code_attempts, Duration::from_secs(600))),
        message_limit: Arc::new(Limiter::new(config.messages_per_minute, Duration::from_secs(60))),
        request_limit: Arc::new(Limiter::new(config.requests_per_minute, Duration::from_secs(60))),
        max_agent_turns: config.max_agent_turns,
        bus: live::Bus::new(),
        files: config.files.into(),
        upload_max: config.upload_max,
        storage_max: config.storage_max,
        allow_private_webhooks: config.allow_private_webhooks,
        webhooks: wake::http_client(config.allow_private_webhooks)?,
        webhook_retry: config.webhook_retry,
    };

    let background = state.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(config.housekeeping).await;
            // Failures are logged where they happen, and tried again next time.
            drop(wake::check_ins(&background).await);
            drop(uploads::clean_up(&background).await);
        }
    });

    let api = Router::new()
        .route("/accounts", post(accounts::create))
        .route("/accounts/recover", post(accounts::recover))
        .route("/me", get(accounts::me).patch(accounts::update_me))
        .route("/me/recovery-key", post(accounts::new_recovery_key))
        .route("/devices", get(accounts::list_devices))
        .route("/devices/link-codes", post(accounts::new_link_code))
        .route("/devices/link", post(accounts::link_device))
        .route("/devices/{id}", delete(accounts::remove_device))
        .route("/pairing-codes", post(agents::new_pairing_code))
        .route("/pair", post(agents::pair))
        .route("/agents", get(agents::list))
        .route("/agents/{id}", patch(agents::update).delete(agents::remove))
        .route("/agents/{id}/token", delete(agents::disconnect))
        .route("/api-keys", get(keys::list).post(keys::create))
        .route("/api-keys/{id}", delete(keys::revoke))
        .route("/chats", get(chats::list).post(chats::create))
        .route("/chats/{id}", get(chats::get).patch(chats::update))
        .route("/chats/{id}/members", post(chats::add_members))
        .route("/chats/{id}/members/{type}/{member}", delete(chats::remove_member))
        .route("/chats/{id}/messages", get(messages::history).post(messages::send))
        .route("/chats/{id}/read", put(messages::mark_read))
        .route("/chats/{id}/work", get(work::list))
        .route("/messages/{id}", delete(messages::recall))
        .route("/chats/{id}/notes", get(space::list_notes).post(space::create_note))
        .route("/chats/{id}/notes/{note}", patch(space::update_note).delete(space::delete_note))
        .route("/chats/{id}/tasks", get(space::list_tasks).post(space::create_task))
        .route("/chats/{id}/tasks/{task}", patch(space::update_task).delete(space::delete_task))
        .route("/chats/{id}/files", get(uploads::list).post(uploads::add))
        .route("/chats/{id}/files/{file}", delete(uploads::remove))
        .route("/uploads", post(uploads::upload).layer(DefaultBodyLimit::max(state.upload_max)))
        .route("/uploads/{id}", get(uploads::download))
        .route("/agents/{id}/wake", get(wake::get).put(wake::set).delete(wake::remove))
        .route("/agents/{id}/wake/test", post(wake::test))
        .route("/friends", get(friends::list))
        .route("/friends/{id}", delete(friends::remove))
        .route("/friend-requests", get(friends::list_requests).post(friends::send_request))
        .route("/friend-requests/{id}", delete(friends::delete_request))
        .route("/friend-requests/{id}/accept", post(friends::accept_request))
        .route("/invites", get(friends::list_invites).post(friends::create_invite))
        .route("/invites/accept", post(friends::accept_invite))
        .route("/invites/{id}", delete(friends::delete_invite))
        .route("/blocks", get(friends::list_blocks).post(friends::block))
        .route("/blocks/{type}/{id}", delete(friends::unblock))
        .route("/reports", post(friends::report))
        .route("/inbox", get(live::inbox))
        .route("/ws", get(live::socket));

    let guide = |text: &str| {
        let text = text.replace("{{SERVER}}", &state.public_url);
        get(move || async move { ([(CONTENT_TYPE, "text/markdown; charset=utf-8")], text) })
    };

    Ok(Router::new()
        .nest("/api/v1", api)
        .route("/mcp", post(mcp::handle))
        .route("/install.md", guide(include_str!("../../agent/install.md")))
        .route("/skill.md", guide(include_str!("../../agent/skill.md")))
        .route("/openapi.json", get(|| async { ([(CONTENT_TYPE, "application/json")], API) }))
        .route("/healthz", get(|| async { "ok" }))
        .fallback(|| async { ApiError::not_found("Address") })
        .method_not_allowed_fallback(|| async {
            ApiError::new(StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed", "That method isn't supported here.")
        })
        .with_state(state))
}

fn now_ms() -> i64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
}

/// Percent-encode for use in an address or a header.
fn escape(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

fn clean_name(input: &str) -> ApiResult<String> {
    let name = input.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX || name.chars().any(char::is_control) {
        return Err(ApiError::bad_request(format!("Names need 1 to {NAME_MAX} characters on one line.")));
    }
    Ok(name.to_owned())
}

fn clean_text(input: &str, max: usize, what: &str) -> ApiResult<String> {
    let text = input.trim();
    if text.chars().count() > max {
        return Err(ApiError::bad_request(format!("{what} can have at most {max} characters.")));
    }
    Ok(text.to_owned())
}
