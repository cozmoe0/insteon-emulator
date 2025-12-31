//! Insteon PLM (PowerLinc Modem) Protocol Implementation
//!
//! This module handles communication with Insteon devices through a PLM.

use anyhow::{Context, Result};
use bytes::{Buf, BytesMut};
use std::fmt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_serial::SerialPort;

/// Insteon device address (3 bytes)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InsteonAddress([u8; 3]);

impl InsteonAddress {
    pub fn new(bytes: [u8; 3]) -> Self {
        Self(bytes)
    }

    pub fn from_str(s: &str) -> Result<Self> {
        let parts: Vec<&str> = s.split('.').collect();
        if parts.len() != 3 {
            anyhow::bail!("Invalid Insteon address format. Expected XX.XX.XX");
        }

        let mut bytes = [0u8; 3];
        for (i, part) in parts.iter().enumerate() {
            bytes[i] = u8::from_str_radix(part, 16)
                .context("Failed to parse hex byte")?;
        }

        Ok(Self(bytes))
    }

    pub fn as_bytes(&self) -> &[u8; 3] {
        &self.0
    }
}

impl fmt::Display for InsteonAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02X}.{:02X}.{:02X}", self.0[0], self.0[1], self.0[2])
    }
}

/// Insteon message types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageType {
    DirectMessage,
    DirectAck,
    DirectNak,
    Broadcast,
    AllLinkBroadcast,
    AllLinkCleanup,
}

impl MessageType {
    fn from_flags(flags: u8) -> Self {
        match flags & 0xE0 {
            0x00 => Self::DirectMessage,
            0x20 => Self::DirectAck,
            0x40 => Self::DirectNak,
            0x80 => Self::Broadcast,
            0xC0 => Self::AllLinkBroadcast,
            0xA0 => Self::AllLinkCleanup,
            _ => Self::DirectMessage,
        }
    }

    fn to_flags(self) -> u8 {
        match self {
            Self::DirectMessage => 0x0F,
            Self::DirectAck => 0x2F,
            Self::DirectNak => 0x4F,
            Self::Broadcast => 0x8F,
            Self::AllLinkBroadcast => 0xCF,
            Self::AllLinkCleanup => 0xAF,
        }
    }
}

/// Insteon standard commands
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    LightOn,
    LightOff,
    LightOnFast,
    LightOffFast,
    LightBrighten,
    LightDim,
    StatusRequest,
    GetOperatingFlags,
    SetOperatingFlags,
    InstantChange,
}

impl Command {
    pub fn code(&self) -> u8 {
        match self {
            Self::LightOn => 0x11,
            Self::LightOff => 0x13,
            Self::LightOnFast => 0x12,
            Self::LightOffFast => 0x14,
            Self::LightBrighten => 0x15,
            Self::LightDim => 0x16,
            Self::StatusRequest => 0x19,
            Self::GetOperatingFlags => 0x1F,
            Self::SetOperatingFlags => 0x20,
            Self::InstantChange => 0x21,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            0x11 => Some(Self::LightOn),
            0x13 => Some(Self::LightOff),
            0x12 => Some(Self::LightOnFast),
            0x14 => Some(Self::LightOffFast),
            0x15 => Some(Self::LightBrighten),
            0x16 => Some(Self::LightDim),
            0x19 => Some(Self::StatusRequest),
            0x1F => Some(Self::GetOperatingFlags),
            0x20 => Some(Self::SetOperatingFlags),
            0x21 => Some(Self::InstantChange),
            _ => None,
        }
    }
}

/// PLM Commands
#[derive(Debug, Clone)]
pub enum PlmCommand {
    GetImInfo,
    SendStandardMessage {
        address: InsteonAddress,
        flags: u8,
        cmd1: u8,
        cmd2: u8,
    },
    SendExtendedMessage {
        address: InsteonAddress,
        flags: u8,
        cmd1: u8,
        cmd2: u8,
        data: [u8; 14],
    },
    GetFirstAllLinkRecord,
    GetNextAllLinkRecord,
    StartAllLinking,
    CancelAllLinking,
}

impl PlmCommand {
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            Self::GetImInfo => vec![0x02, 0x60],
            Self::SendStandardMessage { address, flags, cmd1, cmd2 } => {
                let mut bytes = vec![0x02, 0x62];
                bytes.extend_from_slice(address.as_bytes());
                bytes.push(*flags);
                bytes.push(*cmd1);
                bytes.push(*cmd2);
                bytes
            }
            Self::SendExtendedMessage { address, flags, cmd1, cmd2, data } => {
                let mut bytes = vec![0x02, 0x62];
                bytes.extend_from_slice(address.as_bytes());
                bytes.push(*flags | 0x10); // Set extended flag
                bytes.push(*cmd1);
                bytes.push(*cmd2);
                bytes.extend_from_slice(data);
                bytes
            }
            Self::GetFirstAllLinkRecord => vec![0x02, 0x69],
            Self::GetNextAllLinkRecord => vec![0x02, 0x6A],
            Self::StartAllLinking => vec![0x02, 0x64, 0x01, 0x00],
            Self::CancelAllLinking => vec![0x02, 0x65],
        }
    }
}

/// PLM Response
#[derive(Debug, Clone)]
pub enum PlmResponse {
    ImInfo {
        address: InsteonAddress,
        dev_cat: u8,
        sub_cat: u8,
        firmware: u8,
    },
    StandardMessageReceived {
        from: InsteonAddress,
        to: InsteonAddress,
        flags: u8,
        cmd1: u8,
        cmd2: u8,
    },
    StandardMessageAck {
        address: InsteonAddress,
        flags: u8,
        cmd1: u8,
        cmd2: u8,
    },
    ExtendedMessageReceived {
        from: InsteonAddress,
        to: InsteonAddress,
        flags: u8,
        cmd1: u8,
        cmd2: u8,
        data: [u8; 14],
    },
    AllLinkRecordResponse {
        flags: u8,
        group: u8,
        address: InsteonAddress,
        link_data: [u8; 3],
    },
}

/// PLM (PowerLinc Modem) interface
pub struct Plm {
    buffer: BytesMut,
}

impl Plm {
    pub fn new() -> Self {
        Self {
            buffer: BytesMut::with_capacity(1024),
        }
    }

    /// Send a command to the PLM
    pub async fn send_command<P: SerialPort + AsyncWriteExt + Unpin>(
        &mut self,
        port: &mut P,
        command: PlmCommand,
    ) -> Result<()> {
        let bytes = command.to_bytes();
        tracing::debug!("Sending PLM command: {:02X?}", bytes);
        port.write_all(&bytes).await?;
        Ok(())
    }

    /// Read and parse a response from the PLM
    pub async fn read_response<P: SerialPort + AsyncReadExt + Unpin>(
        &mut self,
        port: &mut P,
    ) -> Result<Option<PlmResponse>> {
        let mut temp_buf = [0u8; 256];

        // Try to read data
        match port.read(&mut temp_buf).await {
            Ok(0) => return Ok(None),
            Ok(n) => {
                self.buffer.extend_from_slice(&temp_buf[..n]);
                tracing::trace!("Received {} bytes: {:02X?}", n, &temp_buf[..n]);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                return Ok(None);
            }
            Err(e) => return Err(e.into()),
        }

        // Try to parse a message
        self.parse_message()
    }

    fn parse_message(&mut self) -> Result<Option<PlmResponse>> {
        if self.buffer.len() < 2 {
            return Ok(None);
        }

        if self.buffer[0] != 0x02 {
            // Invalid start byte, skip it
            self.buffer.advance(1);
            return self.parse_message();
        }

        let cmd = self.buffer[1];
        match cmd {
            0x60 => self.parse_im_info(),
            0x50 => self.parse_standard_message_received(),
            0x51 => self.parse_extended_message_received(),
            0x57 => self.parse_all_link_record(),
            0x62 => self.parse_standard_message_ack(),
            _ => {
                tracing::warn!("Unknown PLM command: 0x{:02X}", cmd);
                self.buffer.advance(2);
                Ok(None)
            }
        }
    }

    fn parse_im_info(&mut self) -> Result<Option<PlmResponse>> {
        if self.buffer.len() < 9 {
            return Ok(None);
        }

        let address = InsteonAddress::new([
            self.buffer[2],
            self.buffer[3],
            self.buffer[4],
        ]);
        let dev_cat = self.buffer[5];
        let sub_cat = self.buffer[6];
        let firmware = self.buffer[7];

        self.buffer.advance(9);

        Ok(Some(PlmResponse::ImInfo {
            address,
            dev_cat,
            sub_cat,
            firmware,
        }))
    }

    fn parse_standard_message_received(&mut self) -> Result<Option<PlmResponse>> {
        if self.buffer.len() < 11 {
            return Ok(None);
        }

        let from = InsteonAddress::new([
            self.buffer[2],
            self.buffer[3],
            self.buffer[4],
        ]);
        let to = InsteonAddress::new([
            self.buffer[5],
            self.buffer[6],
            self.buffer[7],
        ]);
        let flags = self.buffer[8];
        let cmd1 = self.buffer[9];
        let cmd2 = self.buffer[10];

        self.buffer.advance(11);

        Ok(Some(PlmResponse::StandardMessageReceived {
            from,
            to,
            flags,
            cmd1,
            cmd2,
        }))
    }

    fn parse_standard_message_ack(&mut self) -> Result<Option<PlmResponse>> {
        if self.buffer.len() < 9 {
            return Ok(None);
        }

        let address = InsteonAddress::new([
            self.buffer[2],
            self.buffer[3],
            self.buffer[4],
        ]);
        let flags = self.buffer[5];
        let cmd1 = self.buffer[6];
        let cmd2 = self.buffer[7];

        self.buffer.advance(9);

        Ok(Some(PlmResponse::StandardMessageAck {
            address,
            flags,
            cmd1,
            cmd2,
        }))
    }

    fn parse_extended_message_received(&mut self) -> Result<Option<PlmResponse>> {
        if self.buffer.len() < 25 {
            return Ok(None);
        }

        let from = InsteonAddress::new([
            self.buffer[2],
            self.buffer[3],
            self.buffer[4],
        ]);
        let to = InsteonAddress::new([
            self.buffer[5],
            self.buffer[6],
            self.buffer[7],
        ]);
        let flags = self.buffer[8];
        let cmd1 = self.buffer[9];
        let cmd2 = self.buffer[10];

        let mut data = [0u8; 14];
        data.copy_from_slice(&self.buffer[11..25]);

        self.buffer.advance(25);

        Ok(Some(PlmResponse::ExtendedMessageReceived {
            from,
            to,
            flags,
            cmd1,
            cmd2,
            data,
        }))
    }

    fn parse_all_link_record(&mut self) -> Result<Option<PlmResponse>> {
        if self.buffer.len() < 10 {
            return Ok(None);
        }

        let flags = self.buffer[2];
        let group = self.buffer[3];
        let address = InsteonAddress::new([
            self.buffer[4],
            self.buffer[5],
            self.buffer[6],
        ]);
        let link_data = [
            self.buffer[7],
            self.buffer[8],
            self.buffer[9],
        ];

        self.buffer.advance(10);

        Ok(Some(PlmResponse::AllLinkRecordResponse {
            flags,
            group,
            address,
            link_data,
        }))
    }
}

impl Default for Plm {
    fn default() -> Self {
        Self::new()
    }
}
