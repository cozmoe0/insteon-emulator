//! Configuration management
//!
//! This module handles loading and parsing configuration files.

use crate::insteon::{DeviceCategory, InsteonDevice};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Main configuration structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Insteon configuration
    pub insteon: InsteonConfig,
    /// HomeKit configuration
    pub homekit: HomeKitConfig,
    /// List of devices
    pub devices: Vec<DeviceConfig>,
}

/// Insteon PLM configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InsteonConfig {
    /// Serial port path (e.g., "/dev/ttyUSB0" on Linux, "COM3" on Windows)
    pub serial_port: String,
    /// Baud rate (typically 19200 for Insteon PLM)
    #[serde(default = "default_baud_rate")]
    pub baud_rate: u32,
}

fn default_baud_rate() -> u32 {
    19200
}

/// HomeKit configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeKitConfig {
    /// HomeKit pairing PIN
    pub pin: String,
    /// Server port
    #[serde(default = "default_port")]
    pub port: u16,
}

fn default_port() -> u16 {
    8080
}

/// Device configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceConfig {
    /// Device Insteon address (format: "XX.XX.XX")
    pub address: String,
    /// Friendly name for the device
    pub name: String,
    /// Device type
    #[serde(rename = "type")]
    pub device_type: String,
}

impl DeviceConfig {
    /// Convert to InsteonDevice
    pub fn to_insteon_device(&self) -> Result<InsteonDevice> {
        let category = match self.device_type.to_lowercase().as_str() {
            "switch" => DeviceCategory::Switch,
            "dimmer" | "bulb" | "light" => DeviceCategory::Dimmer,
            "plug" => DeviceCategory::Plug,
            "outlet" => DeviceCategory::Outlet,
            _ => anyhow::bail!("Unknown device type: {}", self.device_type),
        };

        Ok(InsteonDevice::new(
            self.address.clone(),
            self.name.clone(),
            category,
        ))
    }
}

impl Config {
    /// Load configuration from a TOML file
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let contents = std::fs::read_to_string(path.as_ref())
            .context("Failed to read configuration file")?;

        let config: Config = toml::from_str(&contents)
            .context("Failed to parse configuration file")?;

        config.validate()?;

        Ok(config)
    }

    /// Validate configuration
    fn validate(&self) -> Result<()> {
        // Validate HomeKit PIN format (XXX-XX-XXX)
        if !self.homekit.pin.chars().filter(|c| *c == '-').count() == 2 {
            anyhow::bail!("Invalid HomeKit PIN format. Expected XXX-XX-XXX");
        }

        // Validate devices
        for device in &self.devices {
            // Validate address format
            if device.address.matches('.').count() != 2 {
                anyhow::bail!("Invalid device address format for '{}'. Expected XX.XX.XX", device.name);
            }
        }

        Ok(())
    }

    /// Create a default configuration (for example purposes)
    pub fn default_example() -> Self {
        Self {
            insteon: InsteonConfig {
                serial_port: "/dev/ttyUSB0".to_string(),
                baud_rate: 19200,
            },
            homekit: HomeKitConfig {
                pin: "031-45-154".to_string(),
                port: 8080,
            },
            devices: vec![
                DeviceConfig {
                    address: "1A.2B.3C".to_string(),
                    name: "Living Room Light".to_string(),
                    device_type: "dimmer".to_string(),
                },
                DeviceConfig {
                    address: "4D.5E.6F".to_string(),
                    name: "Kitchen Switch".to_string(),
                    device_type: "switch".to_string(),
                },
                DeviceConfig {
                    address: "7A.8B.9C".to_string(),
                    name: "Bedroom Lamp".to_string(),
                    device_type: "plug".to_string(),
                },
            ],
        }
    }

    /// Save configuration to a TOML file
    pub fn save_to_file<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let contents = toml::to_string_pretty(self)
            .context("Failed to serialize configuration")?;

        std::fs::write(path.as_ref(), contents)
            .context("Failed to write configuration file")?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Config::default_example();
        assert_eq!(config.devices.len(), 3);
        assert_eq!(config.homekit.port, 8080);
        assert_eq!(config.insteon.baud_rate, 19200);
    }

    #[test]
    fn test_device_conversion() {
        let device_config = DeviceConfig {
            address: "1A.2B.3C".to_string(),
            name: "Test Light".to_string(),
            device_type: "dimmer".to_string(),
        };

        let device = device_config.to_insteon_device().unwrap();
        assert_eq!(device.name, "Test Light");
        assert_eq!(device.category, DeviceCategory::Dimmer);
    }
}
