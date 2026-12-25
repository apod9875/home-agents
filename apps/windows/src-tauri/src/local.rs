//! Agents that run on this computer: a program that gets each message and whose output
//! is the reply. The interface can suggest one, but only a yes in a system dialog, which
//! the interface can't press, lets a program run.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use ha_client::{
    Client,
    listen::{self, Options, Report},
};
use ha_protocol::Pair;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, async_runtime::JoinHandle};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

use crate::{
    session::{Answer, Failure, Session, sentence},
    vault::Vault,
};

const TIMEOUT: Duration = Duration::from_secs(600);
const CONTEXT: u32 = 10;
/// Programs known to read a message from their input and print the answer.
const KNOWN: &[(&str, &str, &str)] =
    &[("claude_code", "Claude Code", "claude -p"), ("codex", "Codex", "codex exec -"), ("gemini", "Gemini", "gemini")];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Saved {
    id: String,
    server: String,
    name: String,
    command: String,
    folder: PathBuf,
    on: bool,
}

/// An agent on this computer, for the interface.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalAgent {
    id: String,
    command: String,
    folder: PathBuf,
    on: bool,
    /// Why the last message got no answer.
    problem: Option<String>,
}

#[derive(Serialize)]
pub struct KnownProgram {
    kind: &'static str,
    name: &'static str,
    command: &'static str,
    installed: bool,
}

#[derive(Deserialize)]
pub struct NewLocalAgent {
    name: String,
    kind: String,
    command: String,
    folder: PathBuf,
}

#[derive(Default)]
struct Inner {
    agents: Vec<Saved>,
    running: HashMap<String, JoinHandle<()>>,
    problems: HashMap<String, String>,
}

pub struct Local {
    file: PathBuf,
    vault: Vault,
    inner: Mutex<Inner>,
}

impl Local {
    pub fn new(folder: &Path, vault: Vault) -> io::Result<Self> {
        let file = folder.join("agents.json");
        let agents = match fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => vec![],
            Err(error) => return Err(error),
        };
        Ok(Self { file, vault, inner: Mutex::new(Inner { agents, ..Inner::default() }) })
    }

    fn state(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self, agents: &[Saved]) -> Answer<()> {
        let failed =
            |error: &dyn std::error::Error| Failure::new("disk", format!("The agent couldn't be saved: {error}"));
        let bytes = serde_json::to_vec_pretty(agents).map_err(|error| failed(&error))?;
        fs::write(&self.file, bytes).map_err(|error| failed(&error))
    }
}

/// Start every agent that is switched on. Called once, when the app starts.
pub fn start_all(app: &AppHandle) {
    let local = app.state::<Local>();
    let agents: Vec<Saved> = local.state().agents.iter().filter(|agent| agent.on).cloned().collect();
    for agent in agents {
        start(app, agent);
    }
}

fn start(app: &AppHandle, agent: Saved) {
    let id = agent.id.clone();
    let task = tauri::async_runtime::spawn(run(app.clone(), agent));
    if let Some(old) = app.state::<Local>().state().running.insert(id, task) {
        old.abort();
    }
}

async fn run(app: AppHandle, agent: Saved) {
    let local = app.state::<Local>();
    let note = |problem: Option<String>| {
        let problem = problem.map(|text| sentence(&text));
        let mut inner = local.state();
        let before = match problem.clone() {
            Some(problem) => inner.problems.insert(agent.id.clone(), problem),
            None => inner.problems.remove(&agent.id),
        };
        drop(inner);
        if before != problem {
            changed(&app);
        }
    };
    let client = match local.vault.load(&key(&agent.id)) {
        Ok(Some(token)) => Client::new(&agent.server, Some(token)),
        Ok(None) => return note(Some("Its credential is gone. Remove it and connect it again.".into())),
        Err(failure) => return note(Some(failure.message)),
    };
    let options = Options {
        profile: None,
        folder: Some(agent.folder.clone()),
        allow_others: false,
        timeout: TIMEOUT,
        context: CONTEXT,
        once: false,
        program: words(&agent.command),
    };
    let result = match &client {
        Ok(client) => {
            listen::run(client, &options, |report| match report {
                Report::Answered => note(None),
                Report::Skipped { .. } => {}
                Report::Failed { problem, .. } => note(Some(problem.into())),
                Report::Retrying { error, .. } => note(Some(error.to_string())),
            })
            .await
        }
        Err(error) => return note(Some(error.to_string())),
    };
    // It only ends when the server refuses the credential: the agent was disconnected.
    if result.is_err()
        && let Err(failure) = forget(&app, &agent.id)
    {
        note(Some(failure.message));
    }
}

fn changed(app: &AppHandle) {
    // It fails only while the app is closing.
    drop(app.emit("local-agents", ()));
}

fn key(id: &str) -> String {
    format!("agent:{id}")
}

/// Split a command the way people write one: spaces separate, double quotes keep together.
fn words(command: &str) -> Vec<String> {
    let mut words = vec![];
    let mut word: Option<String> = None;
    let mut quoted = false;
    for letter in command.chars() {
        match letter {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            _ if letter.is_whitespace() && !quoted => words.extend(word.take()),
            _ => word.get_or_insert_default().push(letter),
        }
    }
    words.extend(word);
    words
}

/// False for text that could look like something else in the dialog: line breaks, other
/// control characters, and the marks that reverse the direction of writing.
fn plain(text: &str) -> bool {
    text.chars().count() <= 300
        && !text.chars().any(|letter| {
            letter.is_control()
                || matches!(letter, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}')
        })
}

fn forget(app: &AppHandle, id: &str) -> Answer<()> {
    let local = app.state::<Local>();
    let mut inner = local.state();
    let mut agents = inner.agents.clone();
    agents.retain(|agent| agent.id != id);
    local.write(&agents)?;
    inner.agents = agents;
    inner.problems.remove(id);
    let task = inner.running.remove(id);
    drop(inner);
    local.vault.remove(&key(id))?;
    changed(app);
    // Last, because the task may be the one that is calling.
    if let Some(task) = task {
        task.abort();
    }
    Ok(())
}

#[tauri::command]
pub fn known_programs() -> Vec<KnownProgram> {
    KNOWN
        .iter()
        .map(|&(kind, name, command)| {
            let installed = words(command).first().is_some_and(|program| listen::find(program).is_ok());
            KnownProgram { kind, name, command, installed }
        })
        .collect()
}

#[tauri::command]
pub fn local_agents(local: tauri::State<'_, Local>) -> Vec<LocalAgent> {
    let inner = local.state();
    let show = |agent: &Saved| LocalAgent {
        id: agent.id.clone(),
        command: agent.command.clone(),
        folder: agent.folder.clone(),
        on: agent.on,
        problem: inner.problems.get(&agent.id).cloned(),
    };
    inner.agents.iter().map(show).collect()
}

/// None if the person closes the window instead of choosing.
#[tauri::command]
pub async fn choose_folder(app: AppHandle) -> Option<PathBuf> {
    let (send, chosen) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |path| drop(send.send(path)));
    chosen.await.ok()??.into_path().ok()
}

/// The new agent's id, or None if the person says no.
#[tauri::command]
pub async fn add_local_agent(
    app: AppHandle,
    session: tauri::State<'_, Session>,
    local: tauri::State<'_, Local>,
    input: NewLocalAgent,
) -> Answer<Option<String>> {
    let command = input.command.trim().to_owned();
    let Some(program) = words(&command).into_iter().next() else {
        return Err(Failure::new("program", "Write the command to run."));
    };
    let program = listen::find(&program).map_err(|problem| Failure::new("program", problem))?;
    if !input.folder.is_absolute() || !input.folder.is_dir() {
        return Err(Failure::new("folder", "Choose a folder for it to work in."));
    }

    let name = input.name.trim();
    let shown = format!("{command}\n\nProgram: {}\nFolder: {}", program.display(), input.folder.display());
    if !(plain(&command) && plain(name) && plain(&input.folder.to_string_lossy())) {
        return Err(Failure::new("program", "The name, command and folder can't contain hidden characters."));
    }
    let question = format!(
        "{shown}\n\nHome Agents will run this on your computer each time you or one of your other agents writes to \
         {name}, for as long as the app is open. It also reads the recent messages in that chat, including other \
         people's. It can do whatever the program is allowed to do.",
    );
    let (send, answer) = tokio::sync::oneshot::channel();
    app.dialog()
        .message(question)
        .title("Run this agent on your computer?")
        .buttons(MessageDialogButtons::OkCancelCustom("Run it".into(), "Cancel".into()))
        .show(move |yes| {
            // Nobody waits for the answer if the app is closing.
            let _ = send.send(yes);
        });
    if !answer.await.unwrap_or(false) {
        return Ok(None);
    }

    let client = session.client()?;
    let code = client.new_pairing_code().await?.code;
    let server = session.server();
    let pair = Pair { code, name: input.name, kind: Some(input.kind), intro: None, agent_id: None };
    let paired = Client::new(&server, None)?.pair(&pair).await?;
    let id = paired.agent.id;
    local.vault.save(&key(&id), &paired.token)?;
    let agent = Saved { id: id.clone(), server, name: paired.agent.name, command, folder: input.folder, on: true };
    let mut inner = local.state();
    let agents = [inner.agents.clone(), vec![agent.clone()]].concat();
    local.write(&agents)?;
    inner.agents = agents;
    drop(inner);
    start(&app, agent);
    changed(&app);
    Ok(Some(id))
}

#[tauri::command]
pub fn switch_local_agent(app: AppHandle, local: tauri::State<'_, Local>, id: String, on: bool) -> Answer<()> {
    let mut inner = local.state();
    let mut agents = inner.agents.clone();
    let Some(agent) = agents.iter_mut().find(|agent| agent.id == id) else {
        return Err(Failure::new("not_found", "That agent doesn't run on this computer."));
    };
    agent.on = on;
    let agent = agent.clone();
    local.write(&agents)?;
    inner.agents = agents;
    inner.problems.remove(&id);
    let task = inner.running.remove(&id);
    drop(inner);
    if let Some(task) = task {
        task.abort();
    }
    if on {
        start(&app, agent);
    }
    changed(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_split_the_way_people_write_them() {
        assert_eq!(words("claude -p"), ["claude", "-p"]);
        assert_eq!(
            words(r#" "C:\Program Files\a.exe"  --say "" "two words" "#),
            [r"C:\Program Files\a.exe", "--say", "", "two words"]
        );
        assert!(words("   ").is_empty());
    }

    #[test]
    fn hidden_characters_cannot_change_what_the_dialog_shows() {
        assert!(plain("claude -p"));
        assert!(plain("C:\\Users\\ليلى\\Projects"));
        assert!(!plain("claude -p\n\nProgram: safe"));
        assert!(!plain("run \u{202e}exe.txt"));
        assert!(!plain(&"a".repeat(301)));
    }

    #[test]
    fn problems_read_as_sentences() {
        assert_eq!(sentence("couldn't start codex"), "Couldn't start codex");
        assert_eq!(sentence("élan"), "Élan");
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn every_known_program_has_a_command() {
        assert!(KNOWN.iter().all(|(_, _, command)| !words(command).is_empty()));
    }
}
