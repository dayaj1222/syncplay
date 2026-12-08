use futures_util::{SinkExt, StreamExt};
use serde_json;
use tokio::{
    net::TcpStream,
    sync::mpsc::{Receiver, Sender},
    sync::oneshot::Sender as OneShotSender,
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

use crate::net::{ClientId, ServerMessage, SyncMessage};

pub async fn try_connect(
    url: &str,
) -> Result<WebSocketStream<MaybeTlsStream<TcpStream>>, tokio_tungstenite::tungstenite::Error> {
    let (socket, _) = connect_async(url).await?;
    Ok(socket)
}

async fn run_net_client(
    url: &str,
    tx: Sender<SyncMessage>,
    mut rx: Receiver<SyncMessage>,
    tx_id: OneShotSender<ClientId>,
) -> Result<(), tokio_tungstenite::tungstenite::Error> {
    let mut socket = try_connect(url).await?;

    let mut tx_id = Some(tx_id);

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
                                    println!("Client: Sync message sent");
                                },
                                Err(e)=>{
                                    eprintln!("Client: Failed to send sync mssage: {e}");
                                }
                            }
                        },
                        Err(e)=>{
                            eprintln!("Failed to serialize mpv sync message: {e}");
                        }
                    }
                }else{
                    println!("Client: No message received from mpv. Closing socket..");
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
                                            // if welcome save our client id somewhere for future use.
                                            if let Some(sender) = tx_id.take(){
                                                let _ = sender.send(welcome.client_id);
                                            }

                                        },
                                        ServerMessage::Playback(envelope)=>{
                                            // Playback then transmit it to the tx channel so mpv
                                            // can respond to it
                                            let result = tx.send(envelope.message).await;
                                            match result {
                                                Ok(())=>{
                                                    println!("Client: Messsssage sent to MPV");
                                                },
                                                Err(e)=>{
                                                    eprintln!("Client: Failed to send message to MPV: {e}");
                                                }
                                            }
                                        }
                                    }
                                },
                                Err(e)=>{
                                    eprintln!("Failed to deserialize server message: {e}");
                                }
                            }
                                }
                                _ =>{
                                    eprintln!("Socket message format not matched, closing..");
                                    break;
                                }
                            }

                        },
                        Err(e)=>{
                            eprintln!("Failed to get message: {e}");
                            break;
                        }

                    }
                }else{
                        eprintln!("Client: No message received form server. Closing socket..");
                        break;
                    }
            },

        }
    }
    Ok(())
}
