use crate::error::{ProxyError, Result};
use crate::protocol::types::{PacketFlags, Packet};
use crate::protocol::{Decoder, Encoder};
use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::collections::HashMap;

pub struct PacketParser;

impl PacketParser {
    pub fn parse(data: Bytes) -> Result<Packet> {
        if data.len() < 5 {
            return Err(ProxyError::InvalidPacket("Packet too short".to_string()));
        }

        let mut cursor = data.clone();
        let _packet_length = cursor.get_u32() as usize;
        let flags = PacketFlags(cursor.get_u8());

        let mut offset = 5;

        let crc32_value = if flags.has_crc32() {
            if data.len() < offset + 4 {
                return Err(ProxyError::InvalidPacket("Missing CRC32".to_string()));
            }
            let crc = (&data[offset..offset + 4]).get_u32();
            offset += 4;
            Some(crc)
        } else {
            None
        };

        let uncompressed_size = if flags.has_lz4() {
            if data.len() < offset + 4 {
                return Err(ProxyError::InvalidPacket(
                    "Missing uncompressed size".to_string(),
                ));
            }
            let size = (&data[offset..offset + 4]).get_u32_le();
            offset += 4;
            Some(size as usize)
        } else {
            None
        };

        let payload = if flags.has_lz4() {
            let compressed = &data[offset..];
            let uncompressed_size = uncompressed_size.unwrap();

            lz4::block::decompress(compressed, Some(uncompressed_size as i32))
                .map_err(|e| ProxyError::Compression(format!("LZ4 decompression failed: {}", e)))?
        } else {
            data[offset..].to_vec()
        };

        if flags.has_crc32() {
            let calculated_crc = if flags.has_lz4() {
                let mut crc_data = BytesMut::new();
                crc_data.put_u32_le(uncompressed_size.unwrap() as u32);
                crc_data.put_slice(&data[offset..]);
                crc32fast::hash(&crc_data)
            } else {
                crc32fast::hash(&payload)
            };

            if calculated_crc != crc32_value.unwrap() {
                return Err(ProxyError::InvalidPacket(format!(
                    "CRC32 mismatch: expected {:x}, got {:x}",
                    crc32_value.unwrap(),
                    calculated_crc
                )));
            }
        }

        let use_4byte_size = flags.0 != 0;
        let decoder = Decoder::new(use_4byte_size);
        let message = decoder.decode(Bytes::from(payload))?;

        Ok(Packet {
            message_type: message.message_type,
            data: message.data,
            flags,
            raw: data.to_vec(),
        })
    }

    pub fn build(
        message_type: u8,
        data: HashMap<String, crate::protocol::types::Value>,
        use_compression: bool,
    ) -> Result<Bytes> {
        let encoder = Encoder::new(true);
        let message = crate::protocol::types::Message {
            message_type,
            data,
        };

        let payload = encoder.encode(&message)?;

        let (final_payload, flags) = if use_compression {
            let compressed = lz4::block::compress(&payload, Some(lz4::block::CompressionMode::HIGHCOMPRESSION(9)), false)
                .map_err(|e| ProxyError::Compression(format!("LZ4 compression failed: {}", e)))?;
            (compressed, PacketFlags(PacketFlags::LZ4) | PacketFlags(PacketFlags::CRC32))
        } else {
            (payload.to_vec(), PacketFlags(PacketFlags::CRC32))
        };

        let mut header = BytesMut::new();
        header.put_u32(0);
        header.put_u8(flags.0);

        if flags.has_crc32() {
            let crc_data = if flags.has_lz4() {
                let mut buf = BytesMut::new();
                buf.put_u32_le(payload.len() as u32);
                buf.put_slice(&final_payload);
                buf
            } else {
                BytesMut::from(&final_payload[..])
            };
            let crc = crc32fast::hash(&crc_data);
            header.put_u32(crc);
        }

        if flags.has_lz4() {
            header.put_u32_le(payload.len() as u32);
        }

        let packet_length = (header.len() - 4 + final_payload.len()) as u32;
        (&mut header[0..4]).put_u32(packet_length);

        let mut result = header;
        result.put_slice(&final_payload);

        Ok(result.freeze())
    }
}
