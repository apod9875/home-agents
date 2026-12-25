//! Runs the real `ha` program against a real server.

use std::{net::SocketAddr, path::Path, process::Output, time::Duration};

use ha_client::Client;
use ha_protocol::{Chat, ChatKind, CreateAccount, CreateChat, MemberRef, MemberType, SendMessage};
use serde_json::Value;
use tokio::{process::Command, time::timeout};

async fn start(folder: &Path) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let config = ha_server::Config::new(folder.join("server.sqlite"), address.clone());
    let app = ha_server::build(config).await.unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await.unwrap();
    });
    address
}

async fn ha(folder: &Path, arguments: &[&str]) -> Output {
    let run = Command::new(env!("CARGO_BIN_EXE_ha"))
        .args(arguments)
        .env("HA_CONFIG_DIR", folder.join("config"))
        .env_remove("HA_SERVER")
        .env_remove("HA_TOKEN")
        .env_remove("HA_PROFILE")
        .kill_on_drop(true)
        .output();
    timeout(Duration::from_secs(20), run).await.expect("ha finishes in time").unwrap()
}

fn stdout(output: &Output) -> String {
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout.clone()).unwrap()
}

/// First launch, then an agent paired with the command from the setup message.
async fn paired(folder: &Path) -> (Client, Chat) {
    let server = start(folder).await;
    let session = Client::new(&server, None).unwrap().create_account(&CreateAccount::default()).await.unwrap();
    let owner = Client::new(&server, Some(session.token)).unwrap();
    let code = owner.new_pairing_code().await.unwrap().code;
    let arguments = ["pair", &code, "--server", &server, "--name", "Builder", "--kind", "codex", "--json"];
    let agent: Value = serde_json::from_str(&stdout(&ha(folder, &arguments).await)).unwrap();
    let member = MemberRef { kind: MemberType::Agent, id: agent["id"].as_str().unwrap().into() };
    let chat = CreateChat { kind: ChatKind::Direct, name: None, members: vec![member] };
    let chat = owner.create_chat(&chat).await.unwrap();
    (owner, chat)
}

fn words(text: &str) -> SendMessage {
    SendMessage { text: text.into(), ..SendMessage::default() }
}

#[tokio::test]
async fn agt_7_pair_read_and_send_with_the_command() {
    let folder = tempfile::tempdir().unwrap();
    let (owner, chat) = paired(folder.path()).await;
    assert!(stdout(&ha(folder.path(), &["me"]).await).starts_with("Builder (codex)"));

    let again = ha(folder.path(), &["pair", "0000-0000", "--server", "http://127.0.0.1:1", "--name", "x"]).await;
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("already saved"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let saved = std::fs::metadata(folder.path().join("config/default.json")).unwrap();
        assert_eq!(saved.permissions().mode() & 0o777, 0o600, "only this user can read the token");
    }

    owner.send_message(&chat.id, &words("Are you there?")).await.unwrap();
    let inbox: Value = serde_json::from_str(&stdout(&ha(folder.path(), &["inbox", "--json"]).await)).unwrap();
    assert_eq!(inbox["items"][0]["message"]["text"], "Are you there?");
    let cursor = inbox["cursor"].to_string();
    assert!(stdout(&ha(folder.path(), &["inbox", "--since", &cursor]).await).contains("Nothing new"));

    stdout(&ha(folder.path(), &["send", &chat.id, "Yes, ready."]).await);
    let page = owner.history(&chat.id, None, 10).await.unwrap();
    assert_eq!(page.messages.last().unwrap().text, "Yes, ready.");
    assert!(stdout(&ha(folder.path(), &["history", &chat.id]).await).contains("Builder: Yes, ready."));

    let (report, copy) = (folder.path().join("report.txt"), folder.path().join("copy.txt"));
    std::fs::write(&report, "All good").unwrap();
    stdout(&ha(folder.path(), &["send", &chat.id, "--file", report.to_str().unwrap()]).await);
    let page = owner.history(&chat.id, None, 1).await.unwrap();
    let file = &page.messages[0].attachments[0];
    assert_eq!((file.name.as_str(), file.size), ("report.txt", 8));
    let download = ["download", &file.id, "--to", copy.to_str().unwrap()];
    stdout(&ha(folder.path(), &download).await);
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "All good");
    assert!(!ha(folder.path(), &download).await.status.success(), "an existing file is never replaced");
}

#[tokio::test]
async fn wak_2_listen_runs_a_local_program_and_sends_its_answer() {
    let folder = tempfile::tempdir().unwrap();
    let (owner, chat) = paired(folder.path()).await;
    // The text looks like a shell command. It must arrive as plain text.
    let question = "$(echo hacked) `echo hacked` ; echo hacked";
    let sent = owner.send_message(&chat.id, &words(question)).await.unwrap();

    #[cfg(unix)]
    let program = ["cat"].as_slice();
    #[cfg(windows)]
    let program = ["findstr", "/n", ".*"].as_slice();
    let arguments = [["listen", "--once", "--context", "0", "--"].as_slice(), program].concat();
    stdout(&ha(folder.path(), &arguments).await);

    let page = owner.history(&chat.id, None, 10).await.unwrap();
    let reply = page.messages.last().unwrap();
    assert_eq!(reply.sender.name, "Builder");
    assert_eq!(reply.reply_to.as_ref(), Some(&sent.message.id));
    assert!(reply.text.contains(question), "{}", reply.text);
    let inbox: Value = serde_json::from_str(&stdout(&ha(folder.path(), &["inbox", "--json"]).await)).unwrap();
    assert_eq!(inbox["items"].as_array().unwrap().len(), 0, "the answered message is confirmed");
}

#[tokio::test]
async fn listen_sends_nothing_when_the_program_fails() {
    let folder = tempfile::tempdir().unwrap();
    let (owner, chat) = paired(folder.path()).await;
    owner.send_message(&chat.id, &words("Hello")).await.unwrap();
    let output = ha(folder.path(), &["listen", "--once", "--", "no-such-program-here"]).await;
    assert!(String::from_utf8_lossy(&output.stderr).contains("couldn't start"));
    assert_eq!(owner.history(&chat.id, None, 10).await.unwrap().messages.len(), 1);
}

#[cfg(unix)]
#[tokio::test]
async fn a_program_can_read_attached_files_while_it_runs() {
    let folder = tempfile::tempdir().unwrap();
    let (owner, chat) = paired(folder.path()).await;
    let file = owner.upload("خطة.txt", "text/plain", b"the plan".to_vec()).await.unwrap();
    let message = SendMessage { attachments: vec![file.id], ..words("Read it") };
    owner.send_message(&chat.id, &message).await.unwrap();
    let script = r#"path=$(sed -n 's/^Attached file: .*, saved at //p'); echo "$path"; cat "$path""#;
    stdout(&ha(folder.path(), &["listen", "--once", "--", "sh", "-c", script]).await);

    let page = owner.history(&chat.id, None, 10).await.unwrap();
    let (path, text) = page.messages.last().unwrap().text.split_once('\n').unwrap();
    assert_eq!(text, "the plan");
    assert!(!std::path::Path::new(path).exists(), "the copy is removed afterwards");
}

/// npm installs programs as `.cmd` files on Windows.
#[cfg(windows)]
#[tokio::test]
async fn listen_finds_cmd_programs() {
    let folder = tempfile::tempdir().unwrap();
    let (owner, chat) = paired(folder.path()).await;
    owner.send_message(&chat.id, &words("Hello & goodbye")).await.unwrap();
    let program = folder.path().join("answer.cmd");
    std::fs::write(&program, "@findstr /n \".*\"\r\n").unwrap();
    let program = program.with_extension("");
    stdout(&ha(folder.path(), &["listen", "--once", "--", program.to_str().unwrap(), "an argument & more"]).await);
    let page = owner.history(&chat.id, None, 10).await.unwrap();
    assert!(page.messages.last().unwrap().text.contains("Hello & goodbye"));
}
