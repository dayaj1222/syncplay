use serde::Deserialize;
use serde_json::{Value, json};

use super::Player;
use std::{
    io::{self, BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::Path,
};

#[derive(Deserialize)]
struct MPVResponse {
    error: String,
    data: Option<Value>,
}

pub struct MPV {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
}

impl Player for MPV {
    fn connect<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        let writer = UnixStream::connect(path)?;
        let reader_stream = writer.try_clone()?;

        Ok(Self {
            reader: BufReader::new(reader_stream),
            writer,
        })
    }

    fn play(&mut self) -> io::Result<()> {
        self.send_command(Self::CMD_PLAY)?;
        Ok(())
    }

    fn pause(&mut self) -> io::Result<()> {
        self.send_command(Self::CMD_PAUSE)?;
        Ok(())
    }

    fn seek(&mut self, pos: f64) -> io::Result<()> {
        self.set_property("time-pos", json!(pos))?;
        Ok(())
    }

    fn get_pos(&mut self) -> io::Result<f64> {
        let data = self.send_command(Self::CMD_GET_POS)?;

        data.and_then(|v| v.as_f64())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Expected f64 for time-pos"))
    }
}

impl MPV {
    const CMD_PLAY: &str = r#"{"command": ["set_property", "pause", false]}"#;
    const CMD_PAUSE: &str = r#"{"command": ["set_property", "pause", true]}"#;
    const CMD_TOGGLE_PAUSE: &str = r#"{"command": ["cycle", "pause"]}"#;
    const CMD_STOP: &str = r#"{"command": ["stop"]}"#;
    const CMD_GET_POS: &str = r#"{"command": ["get_property", "time-pos"]}"#;

    fn set_property(&mut self, name: &str, value: Value) -> io::Result<Option<Value>> {
        let cmd = json!({
            "command": ["set_property", name, value]
        });
        self.send_command(&cmd.to_string())
    }

    fn send_command(&mut self, cmd: &str) -> io::Result<Option<Value>> {
        self.writer.write_all(cmd.as_bytes())?;
        self.writer.write_all(b"\n")?;

        let mut line = String::new();

        loop {
            line.clear();
            if self.reader.read_line(&mut line)? == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "mpv closed socket",
                ));
            }

            if let Ok(resp) = serde_json::from_str::<MPVResponse>(&line) {
                if resp.error != "success" {
                    return Err(io::Error::new(io::ErrorKind::Other, resp.error));
                }
                return Ok(resp.data);
            }
        }
    }
}
