//! HomeKit Accessory Protocol Integration
//!
//! This module provides HomeKit accessory implementations for Insteon devices.

use crate::bridge::Bridge;
use crate::insteon::{DeviceCategory, InsteonDevice};
use anyhow::Result;
use hap::{
    accessory::{lightbulb::LightbulbAccessory, outlet::OutletAccessory, switch::SwitchAccessory, AccessoryCategory, AccessoryInformation},
    characteristic::CharacteristicCallbacks,
    server::{IpServer, Server},
    storage::{FileStorage, Storage},
    Config, HapType,
};
use std::sync::Arc;
use tokio::sync::RwLock;

/// HomeKit server wrapper
pub struct HomeKitServer {
    server: Option<IpServer>,
    bridge: Arc<RwLock<Bridge>>,
    pin: String,
    port: u16,
}

impl HomeKitServer {
    /// Create a new HomeKit server
    pub fn new(bridge: Arc<RwLock<Bridge>>, pin: String, port: u16) -> Self {
        Self {
            server: None,
            bridge,
            pin,
            port,
        }
    }

    /// Start the HomeKit server
    pub async fn start(&mut self) -> Result<()> {
        tracing::info!("Starting HomeKit server on port {}", self.port);

        let config = Config {
            pin: self.pin.parse()?,
            name: "Insteon Bridge".into(),
            device_id: hap::MacAddress::from([0x11, 0x22, 0x33, 0x44, 0x55, 0x66]),
            category: AccessoryCategory::Bridge,
            ..Default::default()
        };

        let storage = FileStorage::new("homekit_data")?;

        // Create the bridge accessory
        let bridge_info = AccessoryInformation {
            name: "Insteon-HomeKit Bridge".into(),
            manufacturer: "Insteon Bridge".into(),
            model: "v1.0".into(),
            serial_number: "INST-001".into(),
            firmware_revision: "0.1.0".into(),
            ..Default::default()
        };

        let mut server = IpServer::new(config, storage).await?;

        // Add the bridge itself as the primary accessory
        let bridge_accessory = hap::accessory::bridge::BridgeAccessory::new(1, bridge_info)?;
        server.add_accessory(bridge_accessory).await?;

        // Add all Insteon devices as accessories
        let bridge_lock = self.bridge.read().await;
        let devices = bridge_lock.get_devices().await;

        for (idx, device) in devices.iter().enumerate() {
            let accessory_id = (idx + 2) as u64; // Start from 2 since bridge is 1
            self.add_device_accessory(&mut server, device, accessory_id).await?;
        }

        drop(bridge_lock);

        self.server = Some(server);

        tracing::info!("HomeKit server started. Pair using PIN: {}", self.pin);

        Ok(())
    }

    /// Add a device as a HomeKit accessory
    async fn add_device_accessory(
        &self,
        server: &mut IpServer,
        device: &InsteonDevice,
        accessory_id: u64,
    ) -> Result<()> {
        tracing::info!("Adding device {} as HomeKit accessory {}", device.name, accessory_id);

        let info = AccessoryInformation {
            name: device.name.clone(),
            manufacturer: "Insteon".into(),
            model: format!("{}", device.category),
            serial_number: device.address.clone(),
            firmware_revision: "1.0".into(),
            ..Default::default()
        };

        // Create the appropriate accessory type based on device category
        match device.category {
            DeviceCategory::Dimmer => {
                let bridge = Arc::clone(&self.bridge);
                let device_address = device.address.clone();

                let mut accessory = LightbulbAccessory::new(accessory_id, info)?;

                // Set up on/off callback
                let bridge_clone = Arc::clone(&bridge);
                let addr_clone = device_address.clone();
                accessory.lightbulb.on.on_update(Some(move |current: &bool, new: &bool| {
                    if current != new {
                        let bridge = Arc::clone(&bridge_clone);
                        let addr = addr_clone.clone();
                        let on = *new;
                        tokio::spawn(async move {
                            if let Err(e) = bridge.read().await.set_power(&addr, on).await {
                                tracing::error!("Failed to set power: {}", e);
                            }
                        });
                    }
                    Ok(())
                }));

                // Set up brightness callback
                let bridge_clone = Arc::clone(&bridge);
                let addr_clone = device_address.clone();
                accessory.lightbulb.brightness.on_update(Some(move |current: &i32, new: &i32| {
                    if current != new {
                        let bridge = Arc::clone(&bridge_clone);
                        let addr = addr_clone.clone();
                        let brightness = *new as u8;
                        tokio::spawn(async move {
                            if let Err(e) = bridge.read().await.set_brightness(&addr, brightness).await {
                                tracing::error!("Failed to set brightness: {}", e);
                            }
                        });
                    }
                    Ok(())
                }));

                server.add_accessory(accessory).await?;
            }
            DeviceCategory::Switch => {
                let bridge = Arc::clone(&self.bridge);
                let device_address = device.address.clone();

                let mut accessory = SwitchAccessory::new(accessory_id, info)?;

                // Set up on/off callback
                let bridge_clone = Arc::clone(&bridge);
                let addr_clone = device_address.clone();
                accessory.switch.on.on_update(Some(move |current: &bool, new: &bool| {
                    if current != new {
                        let bridge = Arc::clone(&bridge_clone);
                        let addr = addr_clone.clone();
                        let on = *new;
                        tokio::spawn(async move {
                            if let Err(e) = bridge.read().await.set_power(&addr, on).await {
                                tracing::error!("Failed to set power: {}", e);
                            }
                        });
                    }
                    Ok(())
                }));

                server.add_accessory(accessory).await?;
            }
            DeviceCategory::Plug | DeviceCategory::Outlet => {
                let bridge = Arc::clone(&self.bridge);
                let device_address = device.address.clone();

                let mut accessory = OutletAccessory::new(accessory_id, info)?;

                // Set up on/off callback
                let bridge_clone = Arc::clone(&bridge);
                let addr_clone = device_address.clone();
                accessory.outlet.on.on_update(Some(move |current: &bool, new: &bool| {
                    if current != new {
                        let bridge = Arc::clone(&bridge_clone);
                        let addr = addr_clone.clone();
                        let on = *new;
                        tokio::spawn(async move {
                            if let Err(e) = bridge.read().await.set_power(&addr, on).await {
                                tracing::error!("Failed to set power: {}", e);
                            }
                        });
                    }
                    Ok(())
                }));

                server.add_accessory(accessory).await?;
            }
        }

        Ok(())
    }

    /// Run the HomeKit server
    pub async fn run(mut self) -> Result<()> {
        if let Some(mut server) = self.server.take() {
            tracing::info!("Running HomeKit server...");
            server.run().await?;
        }
        Ok(())
    }
}
