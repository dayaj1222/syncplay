use futures_util::{SinkExt, StreamExt};
use tokio::{
    net::TcpStream,
    sync::mpsc::{Receiver, Sender},
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

use crate::net::{ServerMessage, SyncMessage};

pub async fn try_connect(
    url: &str,
) -> Result<WebSocketStream<MaybeTlsStream<TcpStream>>, tokio_tungstenite::tungstenite::Error> {
    let (socket, _) = connect_async(url).await?;
    Ok(socket)
}

pub async fn run_net_client(
    url: &str,
    tx: Sender<SyncMessage>,
    mut rx: Receiver<SyncMessage>,
) -> Result<(), tokio_tungstenite::tungstenite::Error> {
    let mut socket = try_connect(url).await?;

    loop {
        tokio::select! {
            // Message received from mpv need to be forwarded to socket.
            msg = rx.recv()=>{
                if let Some(msg) = msg{
                    //try to serialize
                    let result = serde_json::to_string(&msg);
                    match result {
                        Ok(sync_message)=>{
                            let result = socket.send(Message::Text(sync_message.into())).await;
                            match result {
                                Ok(())=>{
                                    println!("[client] -> {msg:?}");
                                },
                                Err(e)=>{
                                    eprintln!("[client] Failed to send sync message: {e}");
                                }
                            }
                        },
                        Err(e)=>{
                            eprintln!("[client] Failed to serialize mpv sync message: {e}");
                        }
                    }
                }else{
                    println!("[client] No message received from mpv. Closing socket..");
                    break;
                }


            },
            msg = socket.next()=>{
                if let Some(result) = msg {
                    match result{
                        Ok(msg)=>{
                            match msg{
                                Message::Text(msg)=>{
                                    // Deserialize to ServerMessage
                            let result = serde_json::from_str::<ServerMessage>(&msg.to_string());
                            match result {
                                Ok(server_message)=>{
                                    match server_message {
                                        ServerMessage::Welcome(welcome)=>{
                                            println!("[client] connected as {}", welcome.client_id);
                                        },
                                        ServerMessage::Playback(envelope)=>{
                                            // Playback then transmit it to the tx channel so mpv
                                            // can respond to it
                                            println!("[client] <- {:?}", envelope.message);
                                            let result = tx.send(envelope.message).await;
                                            match result {
                                                Ok(()) => {},
                                                Err(e)=>{
                                                    eprintln!("[client] Failed to send message to MPV: {e}");
                                                }
                                            }
                                        }
                                    }
                                },
                                Err(e)=>{
                                    eprintln!("[client] Failed to deserialize server message: {e}");
                                }
                            }
                                }
                                Message::Ping(_) | Message::Pong(_) => {}
                                _ =>{
                                    eprintln!("[client] Socket message format not matched, closing..");
                                    break;
                                }
                            }

                        },
                        Err(e)=>{
                            eprintln!("[client] Failed to get message: {e}");
                            break;
                        }

                    }
                }else{
                        eprintln!("[client] No message received from server. Closing socket..");
                        break;
                    }
            },

        }
    }
    Ok(())
}
