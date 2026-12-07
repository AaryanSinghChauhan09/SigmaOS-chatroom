//! SigmaOS-chatroom — chat room CLI.
//!
//! Commands (room state at --file PATH, default $XDG_DATA_HOME/sigmaos/room.json):
//!   create <name> [--topic T]     join <nick> [--addr A]
//!   leave <nick>                  say <nick> "text"
//!   users                         history [N]
//!   ban <nick> | unban <nick>     topic [T]

use sigmaos_chatroom::{ChatRoom, ChatUser, MessagePayload};
use std::path::PathBuf;
use std::process::ExitCode;

fn state_path() -> PathBuf {
    std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share")
        })
        .join("sigmaos/room.json")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut path = state_path();
    let mut rest = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--file" && i + 1 < args.len() {
            path = PathBuf::from(&args[i + 1]);
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    if rest.is_empty() {
        eprintln!(
            "usage: chatroom [--file PATH] create|join|leave|say|users|history|ban|unban|topic ..."
        );
        return ExitCode::from(2);
    }
    let fail = |e: String| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    };
    // load or create room
    let mut room = match ChatRoom::load_from(&path) {
        Ok(r) => r,
        Err(_) => ChatRoom::new("lobby"),
    };
    let persist = |r: &ChatRoom| -> Result<(), String> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        r.save_to(&path).map_err(|e| e.to_string())
    };
    let cmd = rest[0].as_str();
    let code = match cmd {
        "create" => {
            let Some(name) = rest.get(1) else {
                return ExitCode::from(2);
            };
            let mut topic = String::new();
            let mut j = 2;
            while j < rest.len() {
                if rest[j] == "--topic" {
                    if let Some(t) = rest.get(j + 1) {
                        topic = t.clone();
                    }
                    j += 2;
                } else {
                    j += 1;
                }
            }
            let mut r = ChatRoom::new(name);
            r.topic = topic;
            match persist(&r) {
                Ok(()) => {
                    println!("created room '{}'", r.name);
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        "join" => {
            let Some(nick) = rest.get(1) else {
                return ExitCode::from(2);
            };
            let addr = rest
                .iter()
                .skip(2)
                .find(|s| !s.starts_with("--"))
                .cloned()
                .unwrap_or_else(|| "local".into());
            let user = match ChatUser::new(nick, addr) {
                Ok(u) => u,
                Err(e) => return fail(e.to_string()),
            };
            match room.join(user) {
                Ok(()) => match persist(&room) {
                    Ok(()) => {
                        println!("{nick} joined '{}'", room.name);
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e),
                },
                Err(e) => fail(e.to_string()),
            }
        }
        "leave" => {
            let Some(nick) = rest.get(1) else {
                return ExitCode::from(2);
            };
            match room.leave(nick) {
                Some(_) => match persist(&room) {
                    Ok(()) => {
                        println!("{nick} left");
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e),
                },
                None => fail(format!("{nick} not in room")),
            }
        }
        "say" => {
            let (Some(nick), Some(text)) = (rest.get(1), rest.get(2)) else {
                return ExitCode::from(2);
            };
            match room.post_message(nick, text) {
                Ok(id) => match persist(&room) {
                    Ok(()) => {
                        println!("msg {id}: {nick}: {text}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e),
                },
                Err(e) => fail(e.to_string()),
            }
        }
        "users" => {
            let mut users: Vec<_> = room.members.values().collect();
            users.sort_by(|a, b| a.nickname.cmp(&b.nickname));
            for u in users {
                println!("{} ({:?}) {}", u.nickname, u.status, u.address);
            }
            ExitCode::SUCCESS
        }
        "history" => {
            let n = rest
                .get(1)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(usize::MAX);
            let hist: Vec<_> = room.history().iter().rev().take(n).collect();
            for m in hist.into_iter().rev() {
                match &m.payload {
                    MessagePayload::Text(t) => println!("#{} {}: {}", m.id, m.sender, t),
                    MessagePayload::FileAnnouncement {
                        filename,
                        size_bytes,
                    } => println!("#{} {}: [file {filename} {size_bytes}B]", m.id, m.sender),
                    MessagePayload::SystemNotice(t) => println!("#{} [system] {}", m.id, t),
                }
            }
            ExitCode::SUCCESS
        }
        "ban" | "unban" => {
            let Some(nick) = rest.get(1) else {
                return ExitCode::from(2);
            };
            if cmd == "ban" {
                room.banned.push(nick.clone());
                room.leave(nick);
            } else {
                room.banned.retain(|b| b != nick);
            }
            match persist(&room) {
                Ok(()) => {
                    println!("{cmd} {nick}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        "topic" => {
            if let Some(t) = rest.get(1) {
                room.topic = t.clone();
            }
            println!("topic: {}", room.topic);
            match persist(&room) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => fail(e),
            }
        }
        _ => {
            eprintln!("unknown command: {cmd}");
            ExitCode::from(2)
        }
    };
    code
}
