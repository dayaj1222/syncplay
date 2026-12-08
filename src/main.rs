mod net;
mod player;
mod tunnel;

use player::{Player, mpv::MPV};
use std::{
    env::{self},
    io::{self},
    thread,
    time::Duration,
};
use tokio;

use crate::tunnel::Tunnel;
use qr2term;

fn collect_args() -> Vec<String> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!(
            "Usage: {} <host|guest> <mpv_socket> <local address>",
            args[0]
        )
    }

    args
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let args = collect_args();
    let role = &args[1];
    let socket_path = &args[2];
    let addr = &args[3];

    let mut player = MPV::connect(socket_path)?;

    match role.as_str() {
        // host will do everything that guests do + run the server
        "host" => {}
        // Guests will only run mpv connect to it and broadcast their events + response to the
        // others events
        "guest" => {}
        _ => eprintln!("Unknown role '{role}', use 'host' or 'guest'"),
    }

    Ok(())
}
