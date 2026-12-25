//! `ha listen`: run a local program for each message and send back what it prints.

use std::{process::Stdio, time::Duration};

use ha_client::{Client, Error};
use ha_protocol::{InboxItem, MemberType, SendMessage, Style};
use tokio::{io::AsyncWriteExt, process::Command, time};

const WAIT: Duration = Duration::from_secs(25);
const RETRY_MAX: Duration = Duration::from_secs(30);
const REPLY_MAX: usize = 10_000;

pub struct Options {
    pub profile: String,
    pub allow_others: bool,
    pub timeout: Duration,
    pub context: u32,
    pub once: bool,
    pub program: Vec<String>,
}

pub async fn run(client: &Client, options: &Options) -> Result<(), Error> {
    eprintln!("Listening on {}. Press Ctrl+C to stop.", client.server());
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
                eprintln!("{error} Trying again in {} s.", wait.as_secs());
                time::sleep(wait).await;
                pause = (pause * 2).min(RETRY_MAX);
                continue;
            }
        };
        pause = Duration::from_secs(1);
        for item in &inbox.items {
            if item.from_owner || options.allow_others {
                if let Err(problem) = answer(client, options, item).await {
                    eprintln!("Message {}: {problem}", item.message.id);
                }
            } else {
                eprintln!("Skipped a message from {}, who isn't the owner.", item.message.sender.name);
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

async fn answer(client: &Client, options: &Options, item: &InboxItem) -> Result<(), String> {
    let prompt = prompt(client, options.context, item).await.map_err(|error| error.to_string())?;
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
async fn prompt(client: &Client, context: u32, item: &InboxItem) -> Result<String, Error> {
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
    for file in &message.attachments {
        text += &format!("Attached file: {} (to read it: ha download {} --to FILE)\n", file.name, file.id);
    }
    Ok(text)
}

/// The message reaches the program only through its input and environment, never
/// as part of a command line, so its text can't run anything.
async fn run_program(options: &Options, item: &InboxItem, prompt: String) -> Result<String, String> {
    let [program, arguments @ ..] = options.program.as_slice() else {
        return Err("no program to run".into());
    };
    let sender = &item.message.sender;
    let mut child = Command::new(program)
        .args(arguments)
        .env("HA_PROFILE", &options.profile)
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
    fn long_replies_fit_the_message_limit() {
        assert_eq!(shorten("hi"), "hi");
        let short = shorten(&"é".repeat(REPLY_MAX + 5));
        assert_eq!(short.chars().count(), REPLY_MAX);
        assert!(short.ends_with("(shortened)"));
    }
}
