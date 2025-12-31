//! Insteon Device Models
//!
//! This module defines the different types of Insteon devices supported.

use super::protocol::InsteonAddress;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Device category
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceCategory {
    Switch,
    Dimmer,
    Plug,
    Outlet,
}

impl fmt::Display for DeviceCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Switch => write!(f, "Switch"),
            Self::Dimmer => write!(f, "Dimmer"),
            Self::Plug => write!(f, "Plug"),
            Self::Outlet => write!(f, "Outlet"),
        }
    }
}

/// Device state
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceState {
    /// Whether the device is on
    pub on: bool,
    /// Brightness level (0-100), only applicable for dimmers
    pub brightness: Option<u8>,
    /// Whether the device is reachable
    pub reachable: bool,
}

impl Default for DeviceState {
    fn default() -> Self {
        Self {
            on: false,
            brightness: None,
            reachable: false,
        }
    }
}

/// Represents an Insteon device
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InsteonDevice {
    /// Device address
    pub address: String,
    /// Device name
    pub name: String,
    /// Device category
    pub category: DeviceCategory,
    /// Current device state
    #[serde(skip)]
    pub state: DeviceState,
}

impl InsteonDevice {
    pub fn new(address: String, name: String, category: DeviceCategory) -> Self {
        Self {
            address,
            name,
            category,
            state: DeviceState::default(),
        }
    }

    pub fn address(&self) -> anyhow::Result<InsteonAddress> {
        InsteonAddress::from_str(&self.address)
    }

    /// Check if this device supports dimming
    pub fn supports_dimming(&self) -> bool {
        matches!(self.category, DeviceCategory::Dimmer)
    }

    /// Update device state from command response
    pub fn update_state(&mut self, on: bool, brightness: Option<u8>) {
        self.state.on = on;
        if self.supports_dimming() {
            self.state.brightness = brightness;
        }
        self.state.reachable = true;
    }

    /// Mark device as unreachable
    pub fn set_unreachable(&mut self) {
        self.state.reachable = false;
    }

    /// Get brightness as Insteon level (0-255)
    pub fn brightness_to_insteon_level(&self) -> u8 {
        match self.state.brightness {
            Some(b) => ((b as f32 / 100.0) * 255.0) as u8,
            None => if self.state.on { 255 } else { 0 },
        }
    }

    /// Convert Insteon level (0-255) to brightness percentage (0-100)
    pub fn insteon_level_to_brightness(level: u8) -> u8 {
        ((level as f32 / 255.0) * 100.0) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_brightness_conversion() {
        assert_eq!(InsteonDevice::insteon_level_to_brightness(0), 0);
        assert_eq!(InsteonDevice::insteon_level_to_brightness(255), 100);
        assert_eq!(InsteonDevice::insteon_level_to_brightness(127), 49);
    }

    #[test]
    fn test_device_creation() {
        let device = InsteonDevice::new(
            "1A.2B.3C".to_string(),
            "Living Room Light".to_string(),
            DeviceCategory::Dimmer,
        );

        assert_eq!(device.name, "Living Room Light");
        assert_eq!(device.category, DeviceCategory::Dimmer);
        assert!(device.supports_dimming());
        assert!(!device.state.on);
    }
}
