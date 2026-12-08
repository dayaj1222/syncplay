mod net;
mod player;
mod tunnel;

use std::{env, error::Error, process};
use tokio::{net::TcpListener, sync::mpsc};

use crate::tunnel::Tunnel;

const USAGE: &str = "Usage:
  syncplay host  <mpv_socket> <listen address, e.g. 127.0.0.1:7878>
  syncplay guest <mpv_socket> <host URL>";

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    let [_, role, socket_path, addr] = args.as_slice() else {
        eprintln!("{USAGE}");
        process::exit(2);
    };

    // Connect to mpv first, so a wrong socket path fails right away.
    let (reader, writer) = player::client::connect(socket_path).await?;

    // Kept alive until main returns; dropping it stops cloudflared.
    let mut _tunnel = None;

    let url = match role.as_str() {
        // The host runs the server and then joins it like any guest.
        "host" => {
            let listener = TcpListener::bind(addr).await?;
            let local = listener.local_addr()?;
            tokio::spawn(net::server::run(listener));

            match Tunnel::new(&format!("http://{local}")) {
                Ok(tunnel) => {
                    println!("Friend runs: syncplay guest <mpv_socket> {}", tunnel.url());
                    if let Err(e) = qr2term::print_qr(tunnel.url()) {
                        eprintln!("Could not print QR code: {e}");
                    }
                    _tunnel = Some(tunnel);
                }
                Err(e) => eprintln!("No tunnel ({e}), only reachable at ws://{local}"),
            }

            format!("ws://{local}")
        }
        "guest" => addr
            .replacen("https://", "wss://", 1)
            .replacen("http://", "ws://", 1),
        _ => {
            eprintln!("{USAGE}");
            process::exit(2);
        }
    };

    let (to_net, from_mpv) = mpsc::channel(32);
    let (to_mpv, from_net) = mpsc::channel(32);

    // Stop as soon as either side closes.
    tokio::select! {
        result = player::client::start_mpv_sync(reader, writer, to_net, from_net) => result?,
        result = net::client::run_net_client(&url, to_mpv, from_mpv) => result?,
    }

    Ok(())
}
