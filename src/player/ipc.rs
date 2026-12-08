use serde::Deserialize;
use serde_json::{Value, json};
use std::io;
use tokio::io::AsyncWriteExt;
use tokio::net::unix::OwnedWriteHalf;

use crate::player::MPVCommand;

/// request_id of GetPosition, so we can recognise its reply.
pub const POSITION_REQUEST: u64 = 1;

#[derive(Deserialize)]
#[serde(untagged)]
pub enum MPVMessage {
    Response {
        request_id: u64,
        error: String,
        data: Option<Value>,
    },
    Event {
        event: String,
        name: Option<String>,
        data: Option<Value>,
    },
}

pub async fn write_command(writer: &mut OwnedWriteHalf, command: MPVCommand) -> io::Result<()> {
    let message = match command {
        MPVCommand::Play => json!({"command": ["set_property", "pause", false]}),
        MPVCommand::Pause => json!({"command": ["set_property", "pause", true]}),
        MPVCommand::Seek(pos) => json!({"command": ["set_property", "time-pos", pos]}),
        MPVCommand::ObservePause => json!({"command": ["observe_property", 1, "pause"]}),
        MPVCommand::GetPosition => json!({
            "command": ["get_property", "time-pos"],
            "request_id": POSITION_REQUEST
        }),
    };

    writer.write_all(format!("{message}\n").as_bytes()).await
}

pub fn parse_message(line: &str) -> serde_json::Result<MPVMessage> {
    serde_json::from_str(line)
}
