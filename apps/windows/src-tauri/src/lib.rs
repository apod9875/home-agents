//! The Windows app. Rust holds the credential and talks to the server. The interface
//! in `../ui` asks for what it needs through the commands below.

mod live;
mod local;
mod session;
mod vault;

use ha_client::HttpMethod;
use ha_protocol::Attachment;
use serde_json::Value;
use session::{Answer, Failure, Opened, Session};
use tauri::{
    AppHandle, Manager, State, WebviewWindowBuilder, WindowEvent,
    ipc::{InvokeBody, Request, Response},
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use vault::Vault;

/// The parts of the API the interface may call. Calls that answer with a credential
/// for a device are left out, because only Rust may see one.
const API: &[&str] = &[
    "agents",
    "api-keys",
    "blocks",
    "chats",
    "devices",
    "friend-requests",
    "friends",
    "invites",
    "me",
    "messages",
    "pairing-codes",
    "reports",
];

fn allowed(path: &[&str]) -> bool {
    path.first().is_some_and(|first| API.contains(first)) && path != ["devices", "link"]
}

#[tauri::command]
async fn open(session: State<'_, Session>) -> Answer<Opened> {
    session.open().await
}

#[tauri::command]
async fn start_over(session: State<'_, Session>) -> Answer<Opened> {
    session.start_over().await
}

#[tauri::command]
async fn link(session: State<'_, Session>, code: String) -> Answer<Opened> {
    session.link(code).await
}

#[tauri::command]
async fn recover(session: State<'_, Session>, recovery_key: String) -> Answer<Opened> {
    session.recover(recovery_key).await
}

#[tauri::command]
async fn use_server(session: State<'_, Session>, address: String) -> Answer<Opened> {
    session.use_server(&address).await
}

#[tauri::command]
async fn api(
    session: State<'_, Session>,
    method: String,
    path: Vec<String>,
    query: Vec<(String, String)>,
    body: Option<Value>,
) -> Answer<Value> {
    let path: Vec<&str> = path.iter().map(String::as_str).collect();
    let method = match method.as_str() {
        "GET" => HttpMethod::GET,
        "POST" => HttpMethod::POST,
        "PUT" => HttpMethod::PUT,
        "PATCH" => HttpMethod::PATCH,
        "DELETE" => HttpMethod::DELETE,
        _ => return Err(Failure::new("not_allowed", "The app can't make that call.")),
    };
    if !allowed(&path) {
        return Err(Failure::new("not_allowed", "The app can't make that call."));
    }
    Ok(session.client()?.call(method, &path, &query, body.as_ref()).await?)
}

/// The file's bytes are the body. Its name arrives as JSON text, so any language works.
#[tauri::command]
async fn upload(session: State<'_, Session>, request: Request<'_>) -> Answer<Attachment> {
    let header = |name: &str| request.headers().get(name).and_then(|value| value.to_str().ok()).unwrap_or_default();
    let name: String =
        serde_json::from_str(header("file-name")).map_err(|_| Failure::new("bad_file", "The file has no name."))?;
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(Failure::new("bad_file", "The file couldn't be read."));
    };
    Ok(session.client()?.upload(&name, header("file-type"), bytes.clone()).await?)
}

#[tauri::command]
async fn file(session: State<'_, Session>, id: String) -> Answer<Response> {
    Ok(Response::new(session.client()?.download(&id).await?))
}

/// Ask where to save a file. False if the person closes the window instead.
#[tauri::command]
async fn save_file(app: AppHandle, session: State<'_, Session>, id: String, name: String) -> Answer<bool> {
    let (send, chosen) = tokio::sync::oneshot::channel();
    app.dialog().file().set_file_name(name).save_file(move |path| drop(send.send(path)));
    let Ok(Some(path)) = chosen.await else { return Ok(false) };
    let failed = |error: &dyn std::error::Error| Failure::new("disk", format!("The file couldn't be saved: {error}"));
    let path = path.into_path().map_err(|error| failed(&error))?;
    let bytes = session.client()?.download(&id).await?;
    std::fs::write(path, bytes).map_err(|error| failed(&error))?;
    Ok(true)
}

/// Links in messages open in the browser, and only web links do.
#[tauri::command]
fn open_link(app: AppHandle, url: String) -> Answer<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(Failure::new("not_allowed", "Only web links can be opened."));
    }
    app.opener().open_url(url, None::<&str>).map_err(|error| Failure::new("link", error.to_string()))
}

#[tauri::command]
fn starts_at_login(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn start_at_login(app: AppHandle, on: bool) -> Answer<()> {
    let start = app.autolaunch();
    if on { start.enable() } else { start.disable() }.map_err(|error| Failure::new("startup", error.to_string()))
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        // Each fails only if the window is already closing.
        drop(window.show());
        drop(window.unminimize());
        drop(window.set_focus());
    }
}

/// Windows 11 can show a soft tint of the desktop behind the window. Older versions would
/// show the desktop itself, so there the window stays solid.
fn open_window(app: &tauri::App) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?;
    #[cfg(windows)]
    let window = if windows_version::OsVersion::current().build >= 22_000 {
        use tauri::window::{Color, Effect, EffectsBuilder};
        window
            .transparent(true)
            // Windows shows the tint only where the window is painted black. Unpainted, it is white.
            .background_color(Color(0, 0, 0, 0))
            .effects(EffectsBuilder::new().effect(Effect::Mica).build())
            .initialization_script(
                "addEventListener('DOMContentLoaded', () => { document.documentElement.dataset.mica = ''; });",
            )
    } else {
        window
    };
    window.build().map(drop)
}

fn set_up(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // A development build can be pointed at a throwaway folder. A released one can't.
    let test_folder = std::env::var_os("HA_APP_FOLDER").filter(|_| cfg!(debug_assertions));
    let folder = match &test_folder {
        Some(folder) => folder.into(),
        None => app.path().app_config_dir()?,
    };
    std::fs::create_dir_all(&folder)?;
    let vault = Vault { folder: test_folder.map(Into::into) };
    app.manage(local::Local::new(&folder, vault.clone())?);
    let session = Session::new(folder, vault);
    tauri::async_runtime::spawn(live::run(app.handle().clone(), session.watch()));
    app.manage(session);
    local::start_all(app.handle());
    open_window(app)?;

    let open = MenuItem::with_id(app, "open", "Open Home Agents", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("Home Agents")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            open,
            start_over,
            link,
            recover,
            use_server,
            api,
            upload,
            file,
            save_file,
            open_link,
            starts_at_login,
            start_at_login,
            local::known_programs,
            local::local_agents,
            local::choose_folder,
            local::add_local_agent,
            local::switch_local_agent
        ])
        .setup(set_up)
        .on_window_event(|window, event| {
            // Closing the window keeps the app in the tray, so messages still arrive.
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.hide().is_ok()
            {
                api.prevent_close();
            }
        })
        .run(tauri::generate_context!())
        .expect("the app can start");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_cannot_ask_for_a_credential() {
        for path in [vec!["accounts"], vec!["accounts", "recover"], vec!["devices", "link"], vec!["pair"], vec![]] {
            assert!(!allowed(&path), "{path:?}");
        }
        for path in [vec!["me"], vec!["devices", "link-codes"], vec!["chats", "1", "messages"]] {
            assert!(allowed(&path), "{path:?}");
        }
    }
}
