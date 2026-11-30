use serde::{Deserialize, Serialize};
use std::{
    io::{self, BufRead, BufReader, Write},
    net::{TcpListener, TcpStream, ToSocketAddrs},
};

#[derive(Debug, Serialize, Deserialize)]
pub enum SyncMessage {
    Play,
    Pause,
    Seek(f64),
}

pub struct Peer {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl Peer {
    fn from_stream(writer: TcpStream) -> io::Result<Self> {
        let reader_stream = writer.try_clone()?;
        Ok(Self {
            reader: BufReader::new(reader_stream),
            writer,
        })
    }

    pub fn listen(addr: impl ToSocketAddrs) -> io::Result<Self> {
        let listner = TcpListener::bind(addr)?;
        let (stream, _guest_addr) = listner.accept()?;

        Self::from_stream(stream)
    }

    pub fn connect(addr: impl ToSocketAddrs) -> io::Result<Self> {
        let stream = TcpStream::connect(addr)?;
        Self::from_stream(stream)
    }

    pub fn send(&mut self, msg: &SyncMessage) -> io::Result<()> {
        let ser_msg = serde_json::to_string(msg)?;
        self.writer.write_all(ser_msg.as_bytes())?;
        self.writer.write_all(b"\n")?;
        self.writer.flush()?;
        Ok(())
    }
    pub fn recv(&mut self) -> io::Result<SyncMessage> {
        let mut line = String::new();
        if self.reader.read_line(&mut line)? == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "peer disconnected",
            ));
        }
        let msg = serde_json::from_str(&line)?;
        Ok(msg)
    }
}
