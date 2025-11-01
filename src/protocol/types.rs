use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DataType {
    Null = 0,
    Bool = 1,
    Int32 = 2,
    Long = 3,
    Double = 4,
    String = 5,
    Map = 6,
    Array = 7,
    LongString = 8,
}

impl TryFrom<u8> for DataType {
    type Error = crate::error::ProxyError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(DataType::Null),
            1 => Ok(DataType::Bool),
            2 => Ok(DataType::Int32),
            3 => Ok(DataType::Long),
            4 => Ok(DataType::Double),
            5 => Ok(DataType::String),
            6 => Ok(DataType::Map),
            7 => Ok(DataType::Array),
            8 => Ok(DataType::LongString),
            _ => Err(crate::error::ProxyError::Protocol(format!(
                "Unknown type: {}",
                value
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketFlags(pub u8);

impl PacketFlags {
    pub const NONE: u8 = 0x00;
    pub const LZ4: u8 = 0x04;
    pub const CRC32: u8 = 0x08;

    pub fn has_lz4(&self) -> bool {
        self.0 & Self::LZ4 != 0
    }

    pub fn has_crc32(&self) -> bool {
        self.0 & Self::CRC32 != 0
    }
}

impl std::ops::BitOr for PacketFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        PacketFlags(self.0 | rhs.0)
    }
}

impl From<u8> for PacketFlags {
    fn from(value: u8) -> Self {
        PacketFlags(value)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Null,
    Bool(bool),
    Int32(i32),
    Long(i64),
    Double(f64),
    String(String),
    Map(HashMap<String, Value>),
    Array(Vec<Value>),
}

#[derive(Debug, Clone)]
pub struct Packet {
    pub message_type: u8,
    pub data: HashMap<String, Value>,
    pub flags: PacketFlags,
    pub raw: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    #[serde(rename = "type")]
    pub message_type: u8,
    #[serde(flatten)]
    pub data: HashMap<String, Value>,
}
