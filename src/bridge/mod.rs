//! Bridge between Insteon and HomeKit
//!
//! This module coordinates communication between Insteon devices and HomeKit.

use crate::insteon::{InsteonDevice, InsteonManager};
use anyhow::Result;
use std::sync::Arc;

/// Bridge coordinating Insteon and HomeKit
pub struct Bridge {
    insteon_manager: Arc<InsteonManager>,
}

impl Bridge {
    /// Create a new bridge
    pub fn new(insteon_manager: Arc<InsteonManager>) -> Self {
        Self { insteon_manager }
    }

    /// Get all devices
    pub async fn get_devices(&self) -> Vec<InsteonDevice> {
        self.insteon_manager.get_devices().await
    }

    /// Get a specific device
    pub async fn get_device(&self, address: &str) -> Option<InsteonDevice> {
        self.insteon_manager.get_device(address).await
    }

    /// Set device power state
    pub async fn set_power(&self, address: &str, on: bool) -> Result<()> {
        if on {
            self.insteon_manager.turn_on(address, None).await
        } else {
            self.insteon_manager.turn_off(address).await
        }
    }

    /// Set device brightness (for dimmers)
    pub async fn set_brightness(&self, address: &str, brightness: u8) -> Result<()> {
        self.insteon_manager.set_brightness(address, brightness).await
    }

    /// Get device status
    pub async fn get_status(&self, address: &str) -> Result<()> {
        self.insteon_manager.get_status(address).await
    }

    /// Update all device statuses
    pub async fn update_all_statuses(&self) -> Result<()> {
        let devices = self.get_devices().await;

        for device in devices {
            if let Err(e) = self.get_status(&device.address).await {
                tracing::warn!("Failed to get status for device {}: {}", device.address, e);
            }
            tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
        }

        Ok(())
    }
}
