use crate::net::{Envelope, SyncMessage};
use axum::{
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::IntoResponse,
};
use serde_json;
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

    loop {
        tokio::select! {
            msg = socket.recv() => {
                match msg {
                    Some(Ok(message))=>{
                        match message {
                            Message::Text(text) =>{
                                // deserialize to SyncMessage from the client
                                    let result = serde_json::from_str::<SyncMessage>(text.as_str());
                                    match result{
                                        Ok(sync_message)=>{

                                            let client = Envelope{
                                              sender_id:  client_id,
                                              message: sync_message
                                            };
                                        // broadcast to the tx
                                            let result = serde_json::to_string(&client);
                                            match result {
                                                Ok(msg)=>{
                                                    let result = tx.send(msg);
                                                    match result {
                                                        Ok(n)=>{
                                                            println!("Message sent to {n} users");
                                                            }
                                                        Err(e) => {
                                                            println!("Couldn't transmit message: {e}");
                                                        }
                                                    }
                                                },
                                                Err(e)=>{
                                                    println!("Failed to deserialize the message from client: {e}");
                                                }
                                            }

                                        },
                                            Err(e)=>{
                                               println!("Failed to serialize message: {e}") ;
                                            }

                                        }

                            }

                            _ => {
                                todo!()
                            }

                        }
                    },
                    Some(Err(error))=>{
                        print!("{}", error);
                        break;
                    }

                    None=> {
                        break;
                    }
                }
            }

            msg = rx.recv()=> {
                match msg {
                    Ok(message)=>{
                        // message came in the rx channel need to send to the socket
                    let result = socket.send(Message::from( message)).await;
                    match result {
                        Ok(())=>{
                            println!("Message sent successfully");
                        },
                        Err(e)=>{
                            println!("Failed to send the message in socket: {e}");
                            break;
                        }
                    }
                    },

                    Err(e)=>{
                        println!("Failed to send the broadcast: {e}");
                    }
                }
            }
        }
    }
}
