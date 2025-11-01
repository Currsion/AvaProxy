use crate::error::{ProxyError, Result};
use crate::protocol::types::{DataType, Message, Value};
use bytes::{BufMut, BytesMut};
use std::collections::HashMap;

pub struct Encoder {
    use_4byte_size: bool,
}

impl Encoder {
    pub fn new(use_4byte_size: bool) -> Self {
        Self { use_4byte_size }
    }

    pub fn encode(&self, message: &Message) -> Result<BytesMut> {
        let mut buffer = BytesMut::new();
        buffer.put_u8(message.message_type);
        self.encode_map(&mut buffer, &message.data)?;
        Ok(buffer)
    }

    fn encode_value(&self, buffer: &mut BytesMut, value: &Value) -> Result<()> {
        match value {
            Value::Null => {
                buffer.put_u8(DataType::Null as u8);
            }
            Value::Bool(v) => {
                buffer.put_u8(DataType::Bool as u8);
                buffer.put_u8(if *v { 1 } else { 0 });
            }
            Value::Int32(v) => {
                buffer.put_u8(DataType::Int32 as u8);
                buffer.put_i32(*v);
            }
            Value::Long(v) => {
                buffer.put_u8(DataType::Long as u8);
                buffer.put_i64(*v);
            }
            Value::Double(v) => {
                buffer.put_u8(DataType::Double as u8);
                buffer.put_f64(*v);
            }
            Value::String(s) => {
                let bytes = s.as_bytes();
                if bytes.len() <= 65535 {
                    buffer.put_u8(DataType::String as u8);
                    buffer.put_u16(bytes.len() as u16);
                } else {
                    buffer.put_u8(DataType::LongString as u8);
                    buffer.put_u32(bytes.len() as u32);
                }
                buffer.put_slice(bytes);
            }
            Value::Map(m) => {
                buffer.put_u8(DataType::Map as u8);
                self.encode_map(buffer, m)?;
            }
            Value::Array(a) => {
                buffer.put_u8(DataType::Array as u8);
                self.encode_array(buffer, a)?;
            }
        }
        Ok(())
    }

    fn encode_map(&self, buffer: &mut BytesMut, map: &HashMap<String, Value>) -> Result<()> {
        if self.use_4byte_size {
            buffer.put_u32(map.len() as u32);
        } else {
            buffer.put_u16(map.len() as u16);
        }

        for (key, value) in map {
            let key_bytes = key.as_bytes();
            if key_bytes.len() > 65535 {
                return Err(ProxyError::Encoding("Map key too long".to_string()));
            }
            buffer.put_u16(key_bytes.len() as u16);
            buffer.put_slice(key_bytes);
            self.encode_value(buffer, value)?;
        }

        Ok(())
    }

    fn encode_array(&self, buffer: &mut BytesMut, array: &[Value]) -> Result<()> {
        if self.use_4byte_size {
            buffer.put_u32(array.len() as u32);
        } else {
            buffer.put_u16(array.len() as u16);
        }

        for value in array {
            self.encode_value(buffer, value)?;
        }

        Ok(())
    }
}
