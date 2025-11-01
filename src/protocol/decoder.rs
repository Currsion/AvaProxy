use crate::error::{ProxyError, Result};
use crate::protocol::types::{DataType, Message, Value};
use bytes::{Buf, Bytes};
use std::collections::HashMap;

pub struct Decoder {
    use_4byte_size: bool,
}

impl Decoder {
    pub fn new(use_4byte_size: bool) -> Self {
        Self { use_4byte_size }
    }

    pub fn decode(&self, data: Bytes) -> Result<Message> {
        let mut cursor = data;

        if cursor.remaining() < 1 {
            return Err(ProxyError::InvalidPacket("Empty payload".to_string()));
        }

        let message_type = cursor.get_u8();
        let data = self.decode_map(&mut cursor)?;

        Ok(Message {
            message_type,
            data,
        })
    }

    fn decode_value(&self, cursor: &mut Bytes) -> Result<Value> {
        if cursor.remaining() < 1 {
            return Err(ProxyError::Protocol("Unexpected EOF".to_string()));
        }

        let data_type = DataType::try_from(cursor.get_u8())?;

        match data_type {
            DataType::Null => Ok(Value::Null),
            DataType::Bool => {
                if cursor.remaining() < 1 {
                    return Err(ProxyError::Protocol("EOF reading bool".to_string()));
                }
                Ok(Value::Bool(cursor.get_u8() != 0))
            }
            DataType::Int32 => {
                if cursor.remaining() < 4 {
                    return Err(ProxyError::Protocol("EOF reading i32".to_string()));
                }
                Ok(Value::Int32(cursor.get_i32()))
            }
            DataType::Long => {
                if cursor.remaining() < 8 {
                    return Err(ProxyError::Protocol("EOF reading i64".to_string()));
                }
                Ok(Value::Long(cursor.get_i64()))
            }
            DataType::Double => {
                if cursor.remaining() < 8 {
                    return Err(ProxyError::Protocol("EOF reading f64".to_string()));
                }
                Ok(Value::Double(cursor.get_f64()))
            }
            DataType::String => {
                if cursor.remaining() < 2 {
                    return Err(ProxyError::Protocol("EOF reading string length".to_string()));
                }
                let length = cursor.get_u16() as usize;
                if cursor.remaining() < length {
                    return Err(ProxyError::Protocol("EOF reading string data".to_string()));
                }
                let bytes = cursor.copy_to_bytes(length);
                let string = String::from_utf8(bytes.to_vec())
                    .map_err(|e| ProxyError::Protocol(format!("Invalid UTF-8: {}", e)))?;
                Ok(Value::String(string))
            }
            DataType::LongString => {
                if cursor.remaining() < 4 {
                    return Err(ProxyError::Protocol(
                        "EOF reading long string length".to_string(),
                    ));
                }
                let length = cursor.get_u32() as usize;
                if cursor.remaining() < length {
                    return Err(ProxyError::Protocol(
                        "EOF reading long string data".to_string(),
                    ));
                }
                let bytes = cursor.copy_to_bytes(length);
                let string = String::from_utf8(bytes.to_vec())
                    .map_err(|e| ProxyError::Protocol(format!("Invalid UTF-8: {}", e)))?;
                Ok(Value::String(string))
            }
            DataType::Map => Ok(Value::Map(self.decode_map(cursor)?)),
            DataType::Array => Ok(Value::Array(self.decode_array(cursor)?)),
        }
    }

    fn decode_map(&self, cursor: &mut Bytes) -> Result<HashMap<String, Value>> {
        let size = if self.use_4byte_size {
            if cursor.remaining() < 4 {
                return Err(ProxyError::Protocol("EOF reading map size".to_string()));
            }
            cursor.get_u32() as usize
        } else {
            if cursor.remaining() < 2 {
                return Err(ProxyError::Protocol("EOF reading map size".to_string()));
            }
            cursor.get_u16() as usize
        };

        let mut map = HashMap::with_capacity(size);
        for _ in 0..size {
            if cursor.remaining() < 2 {
                return Err(ProxyError::Protocol("EOF reading map key length".to_string()));
            }
            let key_length = cursor.get_u16() as usize;
            if cursor.remaining() < key_length {
                return Err(ProxyError::Protocol("EOF reading map key".to_string()));
            }
            let key_bytes = cursor.copy_to_bytes(key_length);
            let key = String::from_utf8(key_bytes.to_vec())
                .map_err(|e| ProxyError::Protocol(format!("Invalid UTF-8 in key: {}", e)))?;

            let value = self.decode_value(cursor)?;
            map.insert(key, value);
        }

        Ok(map)
    }

    fn decode_array(&self, cursor: &mut Bytes) -> Result<Vec<Value>> {
        let size = if self.use_4byte_size {
            if cursor.remaining() < 4 {
                return Err(ProxyError::Protocol("EOF reading array size".to_string()));
            }
            cursor.get_u32() as usize
        } else {
            if cursor.remaining() < 2 {
                return Err(ProxyError::Protocol("EOF reading array size".to_string()));
            }
            cursor.get_u16() as usize
        };

        let mut array = Vec::with_capacity(size);
        for _ in 0..size {
            array.push(self.decode_value(cursor)?);
        }

        Ok(array)
    }
}
