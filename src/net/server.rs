use crate::net::{Envelope, ServerMessage, SyncMessage, Welcome};
use axum::{
    Router,
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::IntoResponse,
    routing::any,
};
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::{net::TcpListener, sync::broadcast};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub async fn run(listener: TcpListener) {
    let (tx, _) = broadcast::channel::<String>(32);
    let app = Router::new().route("/", any(ws_handler)).with_state(tx);

    if let Err(e) = axum::serve(listener, app).await {
        eprintln!("[server] Server stopped: {e}");
    }
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(tx): State<broadcast::Sender<String>>,
) -> impl IntoResponse {
    let client_id = NEXT_ID.fetch_add(1, Ordering::Relaxed);

    ws.on_upgrade(move |socket| handle_socket(socket, tx, client_id))
}

async fn handle_socket(mut socket: WebSocket, tx: broadcast::Sender<String>, client_id: u64) {
    let mut rx = tx.subscribe();

    // Send Welcome directly to the connecting client.
    let welcome = ServerMessage::Welcome(Welcome { client_id });

    let result = serde_json::to_string(&welcome);

    match result {
        Ok(msg) => {
            let result = socket.send(Message::Text(msg.into())).await;

            match result {
                Ok(()) => {
                    println!("[server] client {client_id} joined");
                }
                Err(e) => {
                    eprintln!("[server] Failed to send Welcome to {client_id}: {e}");
                    return;
                }
            }
        }
        Err(e) => {
            eprintln!("[server] Failed to serialize Welcome for {client_id}: {e}");
            return;
        }
    }

    loop {
        tokio::select! {
            // Client -> Server
            msg = socket.recv() => {
                match msg {
                    Some(Ok(message)) => {
                        match message {
                            Message::Text(text) => {
                                let result =
                                    serde_json::from_str::<SyncMessage>(text.as_str());

                                match result {
                                    Ok(sync_message) => {
                                        println!("[server] client {client_id}: {sync_message:?}");

                                        let envelope = Envelope {
                                            sender_id: client_id,
                                            message: sync_message,
                                        };

                                        let server_message =
                                            ServerMessage::Playback(envelope);

                                        // Serialize and broadcast.
                                        let result =
                                            serde_json::to_string(&server_message);

                                        match result {
                                            Ok(msg) => {
                                                let result = tx.send(msg);

                                                match result {
                                                    Ok(_) => {}
                                                    Err(e) => {
                                                        eprintln!(
                                                            "[server] Couldn't transmit message: {e}"
                                                        );
                                                    }
                                                }
                                            }
                                            Err(e) => {
                                                eprintln!(
                                                    "[server] Failed to serialize server message: {e}"
                                                );
                                            }
                                        }
                                    }
                                    Err(e) => {
                                        eprintln!(
                                            "[server] Failed to deserialize client message: {e}"
                                        );
                                    }
                                }
                            }

                            Message::Ping(_) | Message::Pong(_) => {}

                            _ => {
                                eprintln!("[server] Message other than text appeared on the socket. Closing..");
                                break;
                            }
                        }
                    }

                    Some(Err(error)) => {
                        eprintln!("[server] WebSocket receive error: {error}");
                        break;
                    }

                    None => {
                        break;
                    }
                }
            }

            // Server broadcast -> Client
            result = rx.recv() => {
                match result {
                    Ok(msg) => {
                        let result =
                            serde_json::from_str::<ServerMessage>(&msg);

                        match result {
                            Ok(server_message) => {
                                match server_message {
                                    ServerMessage::Playback(envelope) => {
                                        // Prevent echoing to the original sender.
                                        if envelope.sender_id == client_id {
                                            continue;
                                        }

                                        let result = socket
                                            .send(Message::Text(msg.into()))
                                            .await;

                                        match result {
                                            Ok(()) => {}
                                            Err(e) => {
                                                eprintln!(
                                                    "[server] Failed to send message to {client_id}, closing socket: {e}"
                                                );
                                                break;
                                            }
                                        }
                                    }

                                    ServerMessage::Welcome(_) => {}
                                }
                            }
                            Err(e) => {
                                eprintln!(
                                    "[server] Failed to deserialize broadcast message for {client_id}: {e}"
                                );
                            }
                        }
                    }

                    Err(e) => {
                        // A slow client missed some messages; keep going.
                        eprintln!("[server] Broadcast receive error for {client_id}: {e}");
                    }
                }
            }
        }
    }

    println!("[server] client {client_id} left");
}
