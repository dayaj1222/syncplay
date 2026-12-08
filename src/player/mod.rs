pub mod client;
pub mod ipc;

pub enum MPVCommand {
    Play,
    Pause,
    Seek(f64),
    ObservePause,
    GetPosition,
}
