//! Talks to the running game through the live link mod's pipe.
use serde_json::Value;
use std::io::{Read, Write};
const PIPE: &str = r"\\.\pipe\DeadlockedModBridge";
/// A test names a link of its own, so that it never reaches a game the user is playing.
pub fn own_link() -> Option<String> { std::env::var("DEADLOCKED_BRIDGE").ok().filter(|n| !n.is_empty()) }
fn pipe() -> String { own_link().map_or(PIPE.into(), |n| format!(r"\\.\pipe\{n}")) }
pub fn ask(command: u16, text: &str) -> Result<Value, String> {
    for _ in 0..30 {
        match std::fs::OpenOptions::new().read(true).write(true).open(pipe()) {
            Ok(mut pipe) => {
                let mut message = command.to_le_bytes().to_vec();
                message.extend(text.as_bytes());
                pipe.write_all(&message).map_err(|e| e.to_string())?;
                let mut answer = vec![0; 65536];
                let size = pipe.read(&mut answer).map_err(|e| format!("the game did not answer: {e}"))?;
                let v: Value = serde_json::from_slice(&answer[..size]).map_err(|_| "the game's answer could not be read".to_string())?;
                return if v["status"] == "ok" { Ok(v) } else { Err(v["error"].as_str().unwrap_or("the game refused").into()) };
            }
            Err(e) if e.raw_os_error() == Some(231) => std::thread::sleep(std::time::Duration::from_millis(100)), // another program is talking
            Err(_) => return Err("the game is not running with the live link on".into()),
        }
    }
    Err("the live link is busy with another program".into())
}
