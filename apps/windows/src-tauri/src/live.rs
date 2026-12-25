//! Keeps the live connection open and passes its events to the interface.

use std::time::Duration;

use ha_protocol::{Event, Message};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::watch;

use crate::session::Active;

const RETRY_FIRST: Duration = Duration::from_secs(1);
const RETRY_MAX: Duration = Duration::from_secs(30);
const NOTICE_CHARS: usize = 160;

pub async fn run(app: AppHandle, mut session: watch::Receiver<Option<Active>>) {
    let mut wait = RETRY_FIRST;
    loop {
        let Some(active) = session.borrow_and_update().clone() else {
            if session.changed().await.is_err() {
                return;
            }
            continue;
        };
        tokio::select! {
            connected = listen(&app, &active) => {
                tell(&app, "connection", false);
                if connected {
                    wait = RETRY_FIRST;
                }
                tokio::select! {
                    () = tokio::time::sleep(wait) => wait = (wait * 2).min(RETRY_MAX),
                    changed = session.changed() => if changed.is_err() { return },
                }
            }
            // Another account or server: drop this connection and start again.
            changed = session.changed() => {
                if changed.is_err() {
                    return;
                }
                wait = RETRY_FIRST;
            }
        }
    }
}

/// Runs until the connection ends. True if it was ever open.
async fn listen(app: &AppHandle, active: &Active) -> bool {
    let Ok(mut live) = active.client.live().await else { return false };
    let mut open = false;
    while let Some(event) = live.next().await {
        match &event {
            Event::Ready => {
                open = true;
                tell(app, "connection", true);
                // Anything could have happened while the connection was down.
                tell(app, "live", Event::Resync);
                continue;
            }
            Event::Message { message } => notify(app, active, message),
            _ => {}
        }
        tell(app, "live", event);
    }
    open
}

fn tell(app: &AppHandle, name: &str, payload: impl serde::Serialize + Clone) {
    // Fails only while the app is closing.
    drop(app.emit(name, payload));
}

fn notify(app: &AppHandle, active: &Active, message: &Message) {
    let looking = app.get_webview_window("main").is_some_and(|window| window.is_focused().unwrap_or(false));
    if looking || message.sender.id == active.account_id {
        return;
    }
    let text: String = match message.text.chars().take(NOTICE_CHARS).collect::<String>() {
        text if text.is_empty() => "Sent a file".into(),
        text => text,
    };
    // Notifications can be turned off in the system, which isn't an error here.
    drop(app.notification().builder().title(&message.sender.name).body(text).show());
}
