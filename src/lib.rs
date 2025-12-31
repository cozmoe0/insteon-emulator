//! Insteon-HomeKit Bridge
//!
//! A bridge connecting Insteon smart home devices to Apple HomeKit.
//!
//! This library provides functionality to:
//! - Communicate with Insteon devices through a PowerLinc Modem (PLM)
//! - Expose Insteon devices as HomeKit accessories
//! - Control Insteon devices through the Apple Home app
//!
//! # Example
//!
//! ```rust,no_run
//! use insteon_homekit_bridge::{config::Config, run_bridge};
//!
//! #[tokio::main]
//! async fn main() -> anyhow::Result<()> {
//!     let config = Config::from_file("config.toml")?;
//!     run_bridge(config).await
//! }
//! ```

pub mod bridge;
pub mod config;
pub mod homekit;
pub mod insteon;

use anyhow::Result;
use bridge::Bridge;
use config::Config;
use homekit::HomeKitServer;
use insteon::InsteonManager;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Run the Insteon-HomeKit bridge
pub async fn run_bridge(config: Config) -> Result<()> {
    // Initialize Insteon manager
    tracing::info!("Initializing Insteon manager...");
    let insteon_manager = Arc::new(InsteonManager::new(
        &config.insteon.serial_port,
        config.insteon.baud_rate,
    )?);

    // Initialize PLM
    insteon_manager.initialize().await?;

    // Add devices
    for device_config in config.devices {
        let device = device_config.to_insteon_device()?;
        tracing::info!("Adding device: {} ({})", device.name, device.address);
        insteon_manager.add_device(device).await;
    }

    // Create bridge
    let bridge = Arc::new(RwLock::new(Bridge::new(Arc::clone(&insteon_manager))));

    // Start listening for device messages
    Arc::clone(&insteon_manager).start_listening().await;

    // Update initial device statuses
    tracing::info!("Updating initial device statuses...");
    bridge.read().await.update_all_statuses().await?;

    // Create and start HomeKit server
    tracing::info!("Starting HomeKit server...");
    let mut homekit_server = HomeKitServer::new(
        Arc::clone(&bridge),
        config.homekit.pin.clone(),
        config.homekit.port,
    );

    homekit_server.start().await?;

    // Run the server
    homekit_server.run().await?;

    Ok(())
}
