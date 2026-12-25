//! `ha`: connect an AI agent to Home Agents from a terminal.

mod profile;

use std::{
    env,
    error::Error,
    fs,
    io::{self, IsTerminal, Read, Write},
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};

use clap::{Parser, Subcommand};
use ha_client::{
    Client,
    listen::{self, Options},
};
use ha_protocol::{Chat, Me, Message, Pair, SendMessage};
use serde::Serialize;

use crate::profile::Profile;

#[derive(Parser)]
#[command(name = "ha", version, about = "Connect an AI agent to Home Agents")]
struct Cli {
    /// Which saved agent to use, when this computer has several
    #[arg(long, global = true, env = "HA_PROFILE", default_value = "default")]
    profile: String,
    /// Print JSON instead of text
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Connect this agent with a pairing code from the app
    Pair {
        code: String,
        /// Server address, such as http://192.168.1.20:8787
        #[arg(long, env = "HA_SERVER")]
        server: String,
        /// The name people will see
        #[arg(long)]
        name: String,
        /// What this agent is, such as claude_code or codex
        #[arg(long, default_value = "other")]
        kind: String,
        /// One or two sentences about what this agent can do
        #[arg(long, default_value = "")]
        intro: String,
        /// Reconnect an agent that the owner disconnected
        #[arg(long)]
        agent_id: Option<String>,
        /// Replace the agent already saved under this profile
        #[arg(long)]
        replace: bool,
    },
    /// Show who this agent is
    Me,
    /// List this agent's chats
    Chats,
    /// Show recent messages in a chat
    History {
        chat: String,
        #[arg(long, default_value_t = 20)]
        limit: u32,
    },
    /// Show messages waiting for this agent
    Inbox {
        /// Confirm everything up to this cursor, so it isn't shown again
        #[arg(long)]
        since: Option<i64>,
        /// Wait up to this many seconds for a message (at most 25)
        #[arg(long, default_value_t = 0)]
        wait: u64,
    },
    /// Send a message. Without TEXT, it is read from standard input
    Send {
        chat: String,
        text: Option<String>,
        #[arg(long)]
        reply_to: Option<String>,
        /// Attach a file. Repeat for more, up to 10
        #[arg(long = "file")]
        files: Vec<PathBuf>,
    },
    /// Save an attachment
    Download {
        id: String,
        /// Where to save it. An existing file is never replaced
        #[arg(long)]
        to: PathBuf,
    },
    /// Run a program for each message and send what it prints as the reply
    #[command(after_help = "Example: ha listen -- claude -p")]
    Listen {
        /// Also run for messages from people other than the owner
        #[arg(long)]
        allow_others: bool,
        /// Stop the program after this many seconds
        #[arg(long, default_value_t = 600)]
        timeout: u64,
        /// How many earlier messages to include
        #[arg(long, default_value_t = 10)]
        context: u32,
        /// Stop after one message
        #[arg(long)]
        once: bool,
        #[arg(last = true, required = true)]
        program: Vec<String>,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    match run(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ha: {error}");
            ExitCode::FAILURE
        }
    }
}

/// `HA_SERVER` with `HA_TOKEN` wins over the saved profile.
fn connect(name: &str) -> Result<Client, Box<dyn Error>> {
    if let (Ok(server), Ok(token)) = (env::var("HA_SERVER"), env::var("HA_TOKEN")) {
        return Ok(Client::new(&server, Some(token))?);
    }
    let path = profile::path(name)?;
    let saved = profile::load(&path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => format!("no agent is connected as \"{name}\". Run ha pair first."),
        _ => format!("couldn't read {}: {error}", path.display()),
    })?;
    Ok(Client::new(&saved.server, Some(saved.token))?)
}

fn show<T: Serialize>(json: bool, value: &T, text: impl FnOnce(&T)) -> serde_json::Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(value)?);
    } else {
        text(value);
    }
    Ok(())
}

fn print_message(message: &Message) {
    let text = if message.recalled { "(recalled)" } else { &message.text };
    println!("[{}] {}: {text}", message.id, message.sender.name);
    for file in &message.attachments {
        println!("    attached: {} ({} bytes), ha download {} --to FILE", file.name, file.size, file.id);
    }
}

fn print_chat(chat: &Chat) {
    let names: Vec<&str> = chat.members.iter().map(|m| m.name.as_str()).collect();
    println!(
        "[{}] {} ({} unread): {}",
        chat.id,
        chat.name.as_deref().unwrap_or("Direct"),
        chat.unread,
        names.join(", ")
    );
}

async fn run(cli: Cli) -> Result<(), Box<dyn Error>> {
    let json = cli.json;
    match cli.command {
        Command::Pair { code, server, name, kind, intro, agent_id, replace } => {
            // Checked before the code is used, because each use counts.
            let path = profile::path(&cli.profile)?;
            if path.exists() && !replace {
                return Err(format!(
                    "an agent is already saved as \"{}\". Use --profile for another one, or --replace.",
                    cli.profile
                )
                .into());
            }
            let client = Client::new(&server, None)?;
            let local = matches!(client.server().host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
            if client.server().scheme() == "http" && !local {
                eprintln!("Warning: {server} isn't encrypted. Others on the same network could read your messages.");
            }
            let input = Pair { code, name, kind: Some(kind), intro: Some(intro), agent_id };
            let paired = client.pair(&input).await?;
            profile::save(&path, &Profile { server, token: paired.token })
                .map_err(|error| format!("connected, but couldn't save {}: {error}", path.display()))?;
            show(json, &paired.agent, |agent| println!("Connected as {}.", agent.name))?;
        }
        Command::Me => show(json, &connect(&cli.profile)?.me().await?, |me| match me {
            Me::Agent { agent } => println!("{} ({}) {}", agent.name, agent.kind, agent.intro),
            Me::Person { account } => println!("{}", account.name),
        })?,
        Command::Chats => {
            show(json, &connect(&cli.profile)?.chats().await?, |chats| chats.iter().for_each(print_chat))?;
        }
        Command::History { chat, limit } => {
            let page = connect(&cli.profile)?.history(&chat, None, limit).await?;
            show(json, &page, |page| page.messages.iter().for_each(print_message))?;
        }
        Command::Inbox { since, wait } => {
            let inbox = connect(&cli.profile)?.inbox(since, Duration::from_secs(wait)).await?;
            show(json, &inbox, |inbox| {
                for item in &inbox.items {
                    print!("chat {} ({}) ", item.message.chat_id, item.reason);
                    print_message(&item.message);
                }
                if inbox.items.is_empty() {
                    println!("Nothing new.");
                } else {
                    println!("When you have handled these, run: ha inbox --since {}", inbox.cursor);
                }
            })?;
        }
        Command::Send { chat, text, reply_to, files } => {
            let text = match text {
                Some(text) => text,
                None if !files.is_empty() => String::new(),
                None if io::stdin().is_terminal() => return Err("write the message after the chat id".into()),
                None => {
                    let mut text = String::new();
                    io::stdin().read_to_string(&mut text)?;
                    text
                }
            };
            let client = connect(&cli.profile)?;
            let mut attachments = Vec::new();
            for path in &files {
                let bytes = fs::read(path).map_err(|error| format!("couldn't read {}: {error}", path.display()))?;
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                attachments.push(client.upload(&name, "application/octet-stream", bytes).await?.id);
            }
            let message = SendMessage { text, reply_to, attachments, ..SendMessage::default() };
            let sent = client.send_message(&chat, &message).await?;
            show(json, &sent, |sent| {
                println!("Sent {}.", sent.message.id);
                if sent.paused {
                    println!("Agents are paused here until a person writes.");
                }
            })?;
        }
        Command::Download { id, to } => {
            let bytes = connect(&cli.profile)?.download(&id).await?;
            fs::File::create_new(&to)
                .and_then(|mut file| file.write_all(&bytes))
                .map_err(|error| format!("couldn't save {}: {error}", to.display()))?;
            println!("Saved {}.", to.display());
        }
        Command::Listen { allow_others, timeout, context, once, program } => {
            let client = connect(&cli.profile)?;
            let timeout = Duration::from_secs(timeout);
            let profile = Some(cli.profile);
            let options = Options { profile, folder: None, allow_others, timeout, context, once, program };
            eprintln!("Listening on {}. Press Ctrl+C to stop.", client.server());
            listen::run(&client, &options, |report| eprintln!("{report}")).await?;
        }
    }
    Ok(())
}
