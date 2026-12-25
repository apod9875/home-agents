//! Run a local program for each message and send back what it prints. Used by
//! `ha listen` and by the desktop app.

use std::{
    fmt, fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use ha_protocol::{InboxItem, MemberType, SendMessage, Style};
use tempfile::TempDir;
use tokio::{io::AsyncWriteExt, process::Command, time};

use crate::{Client, Error};

const WAIT: Duration = Duration::from_secs(25);
const RETRY_MAX: Duration = Duration::from_secs(30);
const REPLY_MAX: usize = 10_000;

pub struct Options {
    /// The `ha` profile the program can use for more than its reply.
    pub profile: Option<String>,
    /// Where the program runs. The current folder if there is none.
    pub folder: Option<PathBuf>,
    pub allow_others: bool,
    pub timeout: Duration,
    /// How many earlier messages the program gets.
    pub context: u32,
    /// Stop after one message.
    pub once: bool,
    /// The program and its arguments.
    pub program: Vec<String>,
}

/// What happened, for a log or a screen.
pub enum Report<'a> {
    Answered,
    Skipped { sender: &'a str },
    Failed { message: &'a str, problem: &'a str },
    Retrying { error: &'a Error, wait: Duration },
}

impl fmt::Display for Report<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Answered => write!(f, "Answered a message."),
            Self::Skipped { sender } => write!(f, "Skipped a message from {sender}, who isn't the owner."),
            Self::Failed { message, problem } => write!(f, "Message {message}: {problem}"),
            Self::Retrying { error, wait } => write!(f, "{error} Trying again in {} s.", wait.as_secs()),
        }
    }
}

/// Runs until the credential is refused, or after one message with `once`.
pub async fn run(client: &Client, options: &Options, report: impl Fn(Report<'_>)) -> Result<(), Error> {
    let mut confirmed = None;
    let mut pause = Duration::from_secs(1);
    loop {
        let inbox = match client.inbox(confirmed, WAIT).await {
            Ok(inbox) => inbox,
            Err(error) if error.is_unauthorized() => return Err(error),
            Err(error) => {
                let wait = match &error {
                    Error::Api { retry_after: Some(wait), .. } => *wait,
                    _ => pause,
                };
                report(Report::Retrying { error: &error, wait });
                time::sleep(wait).await;
                pause = (pause * 2).min(RETRY_MAX);
                continue;
            }
        };
        pause = Duration::from_secs(1);
        for item in &inbox.items {
            if item.from_owner || options.allow_others {
                match answer(client, options, item).await {
                    Ok(()) => report(Report::Answered),
                    Err(problem) => report(Report::Failed { message: &item.message.id, problem: &problem }),
                }
            } else {
                report(Report::Skipped { sender: &item.message.sender.name });
            }
            // Confirmed one at a time, so stopping midway repeats at most one message.
            confirmed = Some(item.cursor);
            if options.once {
                client.inbox(confirmed, Duration::ZERO).await?;
                return Ok(());
            }
        }
    }
}

/// The program's full path. On Windows this also finds `.cmd` files, which is how npm
/// installs programs there.
pub fn find(program: &str) -> Result<PathBuf, String> {
    which::which(program)
        .map_err(|_| format!("couldn't start \"{program}\": it wasn't found. Install it, or enter its full path."))
}

async fn answer(client: &Client, options: &Options, item: &InboxItem) -> Result<(), String> {
    // Attachments exist on this computer only while the program runs.
    let files = save_files(client, item).await?;
    let prompt = prompt(client, options.context, item, files.as_ref()).await.map_err(|error| error.to_string())?;
    let reply = run_program(options, item, prompt).await?;
    if reply.is_empty() {
        return Ok(());
    }
    let message = SendMessage {
        text: reply,
        reply_to: Some(item.message.id.clone()),
        // The same message answered twice is sent once.
        client_id: Some(format!("listen-{}", item.message.id)),
        ..SendMessage::default()
    };
    client.send_message(&item.message.chat_id, &message).await.map(drop).map_err(|error| error.to_string())
}

/// What the program reads: who is asking, the group's instructions, recent
/// messages, then the message itself.
async fn prompt(client: &Client, context: u32, item: &InboxItem, files: Option<&TempDir>) -> Result<String, Error> {
    let message = &item.message;
    let place = item.chat_name.as_ref().map_or_else(|| "a direct chat".into(), |name| format!("the group \"{name}\""));
    let mut text = format!(
        "You are taking part in {place} on Home Agents. What you print is sent to the chat as your reply. \
         Print nothing if no reply is needed.\n\n"
    );
    if let Style::Custom { instructions } = &item.style {
        text += &format!("Instructions from the group's owner:\n{instructions}\n\n");
    }
    if context > 0 {
        let earlier = client.history(&message.chat_id, Some(message.seq), context).await?.messages;
        if !earlier.is_empty() {
            text += "Earlier messages:\n";
            for earlier in earlier.iter().filter(|m| !m.recalled) {
                text += &format!("{}: {}\n", earlier.sender.name, earlier.text);
            }
            text += "\n";
        }
    }
    text += &format!("New message from {}:\n{}\n", message.sender.name, message.text);
    for (index, file) in message.attachments.iter().enumerate() {
        if let Some(folder) = files {
            text += &format!("Attached file: {}, saved at {}\n", file.name, saved(folder.path(), index, &file.name));
        }
    }
    Ok(text)
}

async fn save_files(client: &Client, item: &InboxItem) -> Result<Option<TempDir>, String> {
    if item.message.attachments.is_empty() {
        return Ok(None);
    }
    let failed = |error: &dyn fmt::Display| format!("couldn't save an attached file: {error}");
    let folder = TempDir::with_prefix("home-agents-").map_err(|error| failed(&error))?;
    for (index, file) in item.message.attachments.iter().enumerate() {
        let bytes = client.download(&file.id).await.map_err(|error| failed(&error))?;
        fs::write(saved(folder.path(), index, &file.name), bytes).map_err(|error| failed(&error))?;
    }
    Ok(Some(folder))
}

/// The sender chose the file's name, so only its ending is used, and only if it's plain.
fn saved(folder: &Path, index: usize, name: &str) -> String {
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    let plain = (1..=8).contains(&ending.len()) && ending.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let name = if plain { format!("file-{}.{ending}", index + 1) } else { format!("file-{}", index + 1) };
    folder.join(name).display().to_string()
}

/// The message reaches the program only through its input and environment, never
/// as part of a command line, so its text can't run anything.
async fn run_program(options: &Options, item: &InboxItem, prompt: String) -> Result<String, String> {
    let [program, arguments @ ..] = options.program.as_slice() else {
        return Err("no program to run".into());
    };
    let sender = &item.message.sender;
    let mut command = Command::new(find(program)?);
    if let Some(profile) = &options.profile {
        command.env("HA_PROFILE", profile);
    }
    if let Some(folder) = &options.folder {
        command.current_dir(folder);
    }
    // Without this, Windows opens a console window for each message the app answers.
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let mut child = command
        .args(arguments)
        .env("HA_CHAT_ID", &item.message.chat_id)
        .env("HA_MESSAGE_ID", &item.message.id)
        .env("HA_REASON", &item.reason)
        .env("HA_SENDER_TYPE", if sender.kind == MemberType::Agent { "agent" } else { "person" })
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| format!("couldn't start {program}: {error}"))?;
    let mut input = child.stdin.take();
    let feed = async move {
        if let Some(input) = &mut input {
            // A program may finish without reading everything it was given.
            drop(input.write_all(prompt.as_bytes()).await);
        }
        drop(input);
    };
    let finished = time::timeout(options.timeout, async { tokio::join!(feed, child.wait_with_output()).1 }).await;
    let output = finished
        .map_err(|_| format!("{program} took longer than {} s and was stopped", options.timeout.as_secs()))?
        .map_err(|error| format!("{program} failed: {error}"))?;
    if !output.status.success() {
        return Err(format!("{program} ended with {}, so nothing was sent", output.status));
    }
    Ok(shorten(String::from_utf8_lossy(&output.stdout).trim()))
}

fn shorten(text: &str) -> String {
    if text.chars().count() <= REPLY_MAX {
        return text.to_owned();
    }
    let note = "\n\n(shortened)";
    text.chars().take(REPLY_MAX - note.len()).chain(note.chars()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_senders_file_name_cannot_choose_the_place() {
        let folder = Path::new("in");
        let place = |name| saved(folder, 0, name).replace('\\', "/");
        assert_eq!(place("photo.png"), "in/file-1.png");
        assert_eq!(place("../../.bashrc"), "in/file-1.bashrc");
        assert_eq!(place("a.p/../../x"), "in/file-1");
        assert_eq!(place("ملاحظات"), "in/file-1");
    }

    #[test]
    fn long_replies_fit_the_message_limit() {
        assert_eq!(shorten("hi"), "hi");
        let short = shorten(&"é".repeat(REPLY_MAX + 5));
        assert_eq!(short.chars().count(), REPLY_MAX);
        assert!(short.ends_with("(shortened)"));
    }
}
