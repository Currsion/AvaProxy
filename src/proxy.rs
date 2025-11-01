use crate::error::Result;
use crate::protocol::PacketParser;
use bytes::{Buf, BytesMut};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tracing::{error, info};

#[derive(Clone)]
pub struct ProxyConfig {
    pub listen_addr: String,
    pub remote_addr: String,
    pub log_client_packets: bool,
    pub log_server_packets: bool,
}

pub struct ProxyServer {
    config: Arc<ProxyConfig>,
}

impl ProxyServer {
    pub fn new(config: ProxyConfig) -> Self {
        Self {
            config: Arc::new(config),
        }
    }

    pub async fn run(&self) -> Result<()> {
        let listener = TcpListener::bind(&self.config.listen_addr).await?;
        info!("Proxy listening on {}", self.config.listen_addr);
        info!("Forwarding to {}", self.config.remote_addr);

        loop {
            match listener.accept().await {
                Ok((client_stream, client_addr)) => {
                    info!("New connection from {}", client_addr);
                    let config = Arc::clone(&self.config);
                    tokio::spawn(async move {
                        if let Err(e) = Self::handle_connection(client_stream, config).await {
                            error!("Connection error: {}", e);
                        }
                    });
                }
                Err(e) => {
                    error!("Failed to accept connection: {}", e);
                }
            }
        }
    }

    async fn handle_connection(client: TcpStream, config: Arc<ProxyConfig>) -> Result<()> {
        let server = TcpStream::connect(&config.remote_addr).await?;

        let (client_read, client_write) = client.into_split();
        let (server_read, server_write) = server.into_split();

        let client_to_server = {
            let config = Arc::clone(&config);
            tokio::spawn(async move {
                let mut reader = client_read;
                let mut writer = server_write;
                Self::forward_packets(
                    &mut reader,
                    &mut writer,
                    "CLIENT->SERVER",
                    config.log_client_packets,
                )
                .await
            })
        };

        let server_to_client = {
            let config = Arc::clone(&config);
            tokio::spawn(async move {
                let mut reader = server_read;
                let mut writer = client_write;
                Self::forward_packets(
                    &mut reader,
                    &mut writer,
                    "SERVER->CLIENT",
                    config.log_server_packets,
                )
                .await
            })
        };

        let _ = tokio::join!(client_to_server, server_to_client);

        Ok(())
    }

    async fn forward_packets(
        reader: &mut tokio::net::tcp::OwnedReadHalf,
        writer: &mut tokio::net::tcp::OwnedWriteHalf,
        direction: &str,
        log_enabled: bool,
    ) -> Result<()> {
        let mut full_packet = BytesMut::with_capacity(8192);

        loop {
            let packet_length = match Self::read_u32(reader).await {
                Ok(len) => len as usize,
                Err(_) => break,
            };

            full_packet.clear();
            full_packet.reserve(4 + packet_length);
            full_packet.extend_from_slice(&(packet_length as u32).to_be_bytes());

            let buffer_start = full_packet.len();
            full_packet.resize(buffer_start + packet_length, 0);

            if reader.read_exact(&mut full_packet[buffer_start..]).await.is_err() {
                break;
            }

            if log_enabled {
                match PacketParser::parse(full_packet.clone().freeze()) {
                    Ok(packet) => {
                        info!(
                            "{}: {{\"type\":{},\"data\":{}}}",
                            direction,
                            packet.message_type,
                            serde_json::to_string(&packet.data).unwrap_or_default()
                        );
                    }
                    Err(_) => {}
                }
            }

            writer.write_all(&full_packet).await?;
        }

        Ok(())
    }

    async fn read_u32(reader: &mut tokio::net::tcp::OwnedReadHalf) -> std::io::Result<u32> {
        let mut buf = [0u8; 4];
        reader.read_exact(&mut buf).await?;
        Ok((&buf[..]).get_u32())
    }
}
