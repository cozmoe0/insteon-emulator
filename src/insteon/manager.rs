//! Insteon Device Manager
//!
//! This module manages communication with Insteon devices through the PLM.

use super::device::{DeviceCategory, InsteonDevice};
use super::protocol::{Command, InsteonAddress, Plm, PlmCommand, PlmResponse};
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::{timeout, Duration};
use tokio_serial::{SerialPort, SerialPortBuilderExt, SerialStream};

/// Insteon device manager
pub struct InsteonManager {
    port: Arc<RwLock<SerialStream>>,
    plm: Arc<RwLock<Plm>>,
    devices: Arc<RwLock<HashMap<String, InsteonDevice>>>,
}

impl InsteonManager {
    /// Create a new Insteon manager
    pub fn new(serial_port: &str, baud_rate: u32) -> Result<Self> {
        let port = tokio_serial::new(serial_port, baud_rate)
            .open_native_async()
            .context("Failed to open serial port")?;

        tracing::info!("Opened Insteon PLM on {} at {} baud", serial_port, baud_rate);

        Ok(Self {
            port: Arc::new(RwLock::new(port)),
            plm: Arc::new(RwLock::new(Plm::new())),
            devices: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    /// Add a device to manage
    pub async fn add_device(&self, device: InsteonDevice) {
        let address = device.address.clone();
        let mut devices = self.devices.write().await;
        devices.insert(address, device);
    }

    /// Get all devices
    pub async fn get_devices(&self) -> Vec<InsteonDevice> {
        let devices = self.devices.read().await;
        devices.values().cloned().collect()
    }

    /// Get a specific device
    pub async fn get_device(&self, address: &str) -> Option<InsteonDevice> {
        let devices = self.devices.read().await;
        devices.get(address).cloned()
    }

    /// Initialize the PLM and verify connection
    pub async fn initialize(&self) -> Result<()> {
        tracing::info!("Initializing Insteon PLM...");

        let mut port = self.port.write().await;
        let mut plm = self.plm.write().await;

        // Request PLM info
        plm.send_command(&mut *port, PlmCommand::GetImInfo).await?;

        // Wait for response with timeout
        let response = timeout(Duration::from_secs(5), async {
            loop {
                if let Some(resp) = plm.read_response(&mut *port).await? {
                    return Ok::<_, anyhow::Error>(resp);
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .context("Timeout waiting for PLM info")??;

        match response {
            PlmResponse::ImInfo { address, dev_cat, sub_cat, firmware } => {
                tracing::info!(
                    "PLM Info - Address: {}, DevCat: 0x{:02X}, SubCat: 0x{:02X}, Firmware: 0x{:02X}",
                    address, dev_cat, sub_cat, firmware
                );
                Ok(())
            }
            _ => anyhow::bail!("Unexpected response from PLM"),
        }
    }

    /// Turn a device on
    pub async fn turn_on(&self, address: &str, brightness: Option<u8>) -> Result<()> {
        tracing::info!("Turning on device {} with brightness {:?}", address, brightness);

        let insteon_addr = InsteonAddress::from_str(address)?;

        let level = if let Some(b) = brightness {
            ((b as f32 / 100.0) * 255.0) as u8
        } else {
            255
        };

        let command = PlmCommand::SendStandardMessage {
            address: insteon_addr,
            flags: 0x0F,
            cmd1: Command::LightOn.code(),
            cmd2: level,
        };

        let mut port = self.port.write().await;
        let mut plm = self.plm.write().await;

        plm.send_command(&mut *port, command).await?;

        // Wait for ACK
        let _ack = timeout(Duration::from_secs(2), async {
            loop {
                if let Some(resp) = plm.read_response(&mut *port).await? {
                    match resp {
                        PlmResponse::StandardMessageAck { .. } => return Ok::<_, anyhow::Error>(()),
                        _ => continue,
                    }
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .context("Timeout waiting for device ACK")??;

        // Update device state
        let mut devices = self.devices.write().await;
        if let Some(device) = devices.get_mut(address) {
            device.update_state(true, brightness);
        }

        Ok(())
    }

    /// Turn a device off
    pub async fn turn_off(&self, address: &str) -> Result<()> {
        tracing::info!("Turning off device {}", address);

        let insteon_addr = InsteonAddress::from_str(address)?;

        let command = PlmCommand::SendStandardMessage {
            address: insteon_addr,
            flags: 0x0F,
            cmd1: Command::LightOff.code(),
            cmd2: 0x00,
        };

        let mut port = self.port.write().await;
        let mut plm = self.plm.write().await;

        plm.send_command(&mut *port, command).await?;

        // Wait for ACK
        let _ack = timeout(Duration::from_secs(2), async {
            loop {
                if let Some(resp) = plm.read_response(&mut *port).await? {
                    match resp {
                        PlmResponse::StandardMessageAck { .. } => return Ok::<_, anyhow::Error>(()),
                        _ => continue,
                    }
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .context("Timeout waiting for device ACK")??;

        // Update device state
        let mut devices = self.devices.write().await;
        if let Some(device) = devices.get_mut(address) {
            device.update_state(false, None);
        }

        Ok(())
    }

    /// Set brightness for a dimmable device
    pub async fn set_brightness(&self, address: &str, brightness: u8) -> Result<()> {
        tracing::info!("Setting device {} brightness to {}%", address, brightness);

        let device = self.get_device(address).await
            .context("Device not found")?;

        if !device.supports_dimming() {
            anyhow::bail!("Device does not support dimming");
        }

        self.turn_on(address, Some(brightness)).await
    }

    /// Get device status
    pub async fn get_status(&self, address: &str) -> Result<()> {
        tracing::info!("Getting status for device {}", address);

        let insteon_addr = InsteonAddress::from_str(address)?;

        let command = PlmCommand::SendStandardMessage {
            address: insteon_addr,
            flags: 0x0F,
            cmd1: Command::StatusRequest.code(),
            cmd2: 0x00,
        };

        let mut port = self.port.write().await;
        let mut plm = self.plm.write().await;

        plm.send_command(&mut *port, command).await?;

        // Wait for response
        let response = timeout(Duration::from_secs(2), async {
            loop {
                if let Some(resp) = plm.read_response(&mut *port).await? {
                    match resp {
                        PlmResponse::StandardMessageReceived { from, cmd2, .. } if from == insteon_addr => {
                            return Ok::<_, anyhow::Error>(cmd2);
                        }
                        _ => continue,
                    }
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .context("Timeout waiting for status response")??;

        // Update device state
        let mut devices = self.devices.write().await;
        if let Some(device) = devices.get_mut(address) {
            let on = response > 0;
            let brightness = if device.supports_dimming() {
                Some(InsteonDevice::insteon_level_to_brightness(response))
            } else {
                None
            };
            device.update_state(on, brightness);
        }

        Ok(())
    }

    /// Start listening for device messages in the background
    pub async fn start_listening(self: Arc<Self>) {
        tokio::spawn(async move {
            loop {
                let mut port = self.port.write().await;
                let mut plm = self.plm.write().await;

                match plm.read_response(&mut *port).await {
                    Ok(Some(response)) => {
                        drop(port);
                        drop(plm);
                        self.handle_response(response).await;
                    }
                    Ok(None) => {}
                    Err(e) => {
                        tracing::error!("Error reading from PLM: {}", e);
                    }
                }

                drop(port);
                drop(plm);
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        });
    }

    async fn handle_response(&self, response: PlmResponse) {
        match response {
            PlmResponse::StandardMessageReceived { from, cmd1, cmd2, .. } => {
                tracing::debug!("Received message from {}: cmd1=0x{:02X}, cmd2=0x{:02X}",
                    from, cmd1, cmd2);

                let address = from.to_string();
                let mut devices = self.devices.write().await;

                if let Some(device) = devices.get_mut(&address) {
                    // Update device state based on command
                    if let Some(cmd) = Command::from_code(cmd1) {
                        match cmd {
                            Command::LightOn | Command::LightOnFast => {
                                let brightness = if device.supports_dimming() {
                                    Some(InsteonDevice::insteon_level_to_brightness(cmd2))
                                } else {
                                    None
                                };
                                device.update_state(true, brightness);
                            }
                            Command::LightOff | Command::LightOffFast => {
                                device.update_state(false, None);
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
