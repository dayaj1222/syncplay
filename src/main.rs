mod net;
mod player;
mod tunnel;

use net::{Peer, SyncMessage};
use player::{Player, mpv::MPV};
use std::{
    env::{self},
    io::{self},
    thread,
    time::Duration,
};

use crate::tunnel::Tunnel;
use qr2term;

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!(
            "Usage: {} <host|guest> <mpv_socket> <local address>",
            args[0]
        );
        return Ok(());
    }

    let role = &args[1];
    let socket_path = &args[2];
    let addr = &args[3];

    let mut player = MPV::connect(socket_path)?;

    match role.as_str() {
        "host" => {
            let mut tunnel = Tunnel::new(addr)?;
            let tunnel_url = tunnel.url();
            println!("Tunnel URL: {tunnel_url}");
            qr2term::print_qr(tunnel_url).expect("failed to print QR");

            println!("Waiting for guest on {addr}");
            let mut peer = Peer::listen(addr)?;

            loop {
                let pos = player.get_pos()?;
                peer.send(&SyncMessage::Seek(pos))?;
                thread::sleep(Duration::from_millis(500));
            }
        }
        "guest" => {
            println!("Connecting to the host..");
            let mut peer = Peer::connect(addr)?;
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
