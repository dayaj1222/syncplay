pub mod client;
pub mod server;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "lowercase")]
enum SyncMessage {
    Seek(i32),
    Pause,
    Play,
}

type ClientId = u64;

#[derive(Serialize, Deserialize)]
struct Envelope {
    sender_id: ClientId,
    message: SyncMessage,
}
