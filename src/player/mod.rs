use std::{io, path::Path};

pub mod mpv;

pub trait Player {
    fn connect<P: AsRef<Path>>(path: P) -> io::Result<Self>
    where
        Self: Sized;
    fn play(&mut self) -> io::Result<()>;
    fn pause(&mut self) -> io::Result<()>;
    fn seek(&mut self, pos: f64) -> io::Result<()>;
    fn get_pos(&mut self) -> io::Result<f64>;
}
