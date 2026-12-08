use std::{io, path::Path};

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::mpsc::{Receiver, Sender};

use crate::net::SyncMessage;
use crate::player::MPVCommand;
use crate::player::ipc::{MPVMessage, POSITION_REQUEST, parse_message, write_command};

/// A position this close (seconds) to a remote seek is that seek, not a new one.
const SEEK_TOLERANCE: f64 = 1.0;

pub async fn connect<P: AsRef<Path>>(path: P) -> io::Result<(OwnedReadHalf, OwnedWriteHalf)> {
    let stream = UnixStream::connect(path).await?;
    Ok(stream.into_split())
}

/// What we know about mpv, used to avoid echoing remote changes back.
#[derive(Default)]
struct State {
    paused: Option<bool>,
    seeking: bool,
    remote_seek: Option<f64>,
}

impl State {
    /// Remember a remote message and turn it into an mpv command.
    fn apply(&mut self, message: SyncMessage) -> MPVCommand {
        match message {
            SyncMessage::Play => {
                self.paused = Some(false);
                MPVCommand::Play
            }
            SyncMessage::Pause => {
                self.paused = Some(true);
                MPVCommand::Pause
            }
            SyncMessage::Seek(pos) => {
                self.remote_seek = Some(pos);
                MPVCommand::Seek(pos)
            }
        }
    }

    /// Returns a message if the pause change was made locally.
    fn pause_changed(&mut self, paused: bool) -> Option<SyncMessage> {
        // The first value is just the initial state reported by observe_property.
        let previous = self.paused.replace(paused)?;
        (previous != paused).then_some(if paused {
            SyncMessage::Pause
        } else {
            SyncMessage::Play
        })
    }

    /// Returns a message if the seek was made locally.
    fn seeked_to(&mut self, pos: f64) -> Option<SyncMessage> {
        match self.remote_seek.take() {
            Some(target) if (target - pos).abs() < SEEK_TOLERANCE => None,
            _ => Some(SyncMessage::Seek(pos)),
        }
    }
}

/// Forward local mpv changes to `tx` and apply messages from `rx` to mpv.
pub async fn start_mpv_sync(
    reader: OwnedReadHalf,
    mut writer: OwnedWriteHalf,
    tx: Sender<SyncMessage>,
    mut rx: Receiver<SyncMessage>,
) -> io::Result<()> {
    // next_line() is safe to cancel inside select!, read_line() is not.
    let mut lines = BufReader::new(reader).lines();
    let mut state = State::default();

    write_command(&mut writer, MPVCommand::ObservePause).await?;

    loop {
        tokio::select! {
            message = rx.recv() => {
                let Some(message) = message else { return Ok(()) };
                write_command(&mut writer, state.apply(message)).await?;
            }
            line = lines.next_line() => {
                let Some(line) = line? else { return Ok(()) };
                let Ok(message) = parse_message(&line) else { continue };

                let outgoing = match message {
                    MPVMessage::Event { event, name, data } => match event.as_str() {
                        "property-change" if name.as_deref() == Some("pause") => data
                            .and_then(|v| v.as_bool())
                            .and_then(|paused| state.pause_changed(paused)),
                        "seek" => {
                            state.seeking = true;
                            None
                        }
                        // The seek is finished, ask where we landed.
                        "playback-restart" if state.seeking => {
                            state.seeking = false;
                            write_command(&mut writer, MPVCommand::GetPosition).await?;
                            None
                        }
                        _ => None,
                    },
                    MPVMessage::Response { request_id, error, data } => {
                        if request_id == POSITION_REQUEST {
                            data.and_then(|v| v.as_f64())
                                .and_then(|pos| state.seeked_to(pos))
                        } else {
                            if error != "success" {
                                eprintln!("[mpv] error: {error}");
                            }
                            None
                        }
                    }
                };

                if let Some(message) = outgoing {
                    if tx.send(message).await.is_err() {
                        return Ok(());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_changes_are_not_echoed() {
        let mut state = State::default();
        assert!(state.pause_changed(false).is_none());

        state.apply(SyncMessage::Pause);
        assert!(state.pause_changed(true).is_none());
        assert!(matches!(
            state.pause_changed(false),
            Some(SyncMessage::Play)
        ));

        state.apply(SyncMessage::Seek(30.0));
        assert!(state.seeked_to(30.1).is_none());
        assert!(matches!(state.seeked_to(90.0), Some(SyncMessage::Seek(_))));
    }
}
