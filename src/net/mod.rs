pub mod client;
pub mod server;

use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "lowercase")]
pub enum SyncMessage {
    Seek(f64),
    Pause,
    Play,
}

pub type ClientId = u64;

#[derive(Serialize, Deserialize)]
pub struct Envelope {
    pub sender_id: ClientId,
    pub message: SyncMessage,
}

#[derive(Serialize, Deserialize)]
pub struct Welcome {
    pub client_id: ClientId,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "lowercase")]
pub enum ServerMessage {
    Welcome(Welcome),
    Playback(Envelope),
}
