use crate::net::{Envelope, ServerMessage, SyncMessage, Welcome};
use axum::{
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::IntoResponse,
};
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::broadcast;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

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
                    println!("Welcome message sent to: {client_id}");
                }
                Err(e) => {
                    eprintln!("Failed to send Welcome to {client_id}: {e}");
                    return;
                }
            }
        }
        Err(e) => {
            eprintln!("Failed to serialize Welcome for {client_id}: {e}");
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
                                                    Ok(n) => {
                                                        println!("Message sent to {n} users");
                                                    }
                                                    Err(e) => {
                                                        eprintln!(
                                                            "Couldn't transmit message: {e}"
                                                        );
                                                    }
                                                }
                                            }
                                            Err(e) => {
                                                eprintln!(
                                                    "Failed to serialize server message: {e}"
                                                );
                                            }
                                        }
                                    }
                                    Err(e) => {
                                        eprintln!(
                                            "Failed to deserialize client message: {e}"
                                        );
                                    }
                                }
                            }

                            _ => {
                                eprintln!("Message other than text appeard on the socket. CLosing..");
                                break;
                            }
                        }
                    }

                    Some(Err(error)) => {
                        eprintln!("WebSocket receive error: {error}");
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
                                            Ok(()) => {
                                                println!(
                                                    "Message sent to {client_id}"
                                                );
                                            }
                                            Err(e) => {
                                                eprintln!(
                                                    "Failed to send message to {client_id}, closing socket: {e}"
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
                                    "Failed to deserialize broadcast message for {client_id}: {e}"
                                );
                            }
                        }
                    }

                    Err(e) => {
                        // Broadcast receive errors handled later.
                        eprintln!("Broadcast receive error for {client_id}: {e}");
                    }
                }
            }
        }
    }
}
