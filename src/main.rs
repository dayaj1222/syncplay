mod net;
mod player;

use net::{Peer, SyncMessage};
use player::{Player, mpv::MPV};
use std::{
    env::{self},
    io, thread,
    time::Duration,
};

const ADDR: &str = "127.0.0.1:7878";

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprint!("Usage: {} <host|gues> <mpv_socket>", args[0]);
        return Ok(());
    }

    let role = &args[1];
    let socket_path = &args[2];
    let mut player = MPV::connect(socket_path)?;

    match role.as_str() {
        "host" => {
            println!("Waiting for guest on {ADDR}");
            let mut peer = Peer::listen(ADDR)?;

            loop {
                let pos = player.get_pos()?;
                peer.send(&SyncMessage::Seek(pos))?;
                thread::sleep(Duration::from_millis(500));
            }
        }
        "guest" => {
            println!("Connecting to the host..");
            let mut peer = Peer::connect(ADDR)?;
            println!("Connected! Following host...");

            loop {
                match peer.recv()? {
                    SyncMessage::Play => player.play()?,
                    SyncMessage::Pause => player.pause()?,

                    SyncMessage::Seek(target) => {
                        let local = player.get_pos()?;
                        if (target - local).abs() > 0.5 {
                            println!("Drifted ({local:.2}s vs {target:.2}s seeking....)");
                            player.seek(target)?;
                        }
                    }
                }
            }
        }
        _ => eprintln!("Unknown role '{role}', use 'host' or 'guest'"),
    }
    Ok(())
}
