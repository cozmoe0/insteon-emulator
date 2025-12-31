//! Insteon-HomeKit Bridge Application
//!
//! This application bridges Insteon smart home devices to Apple HomeKit,
//! allowing control through the Apple Home app.

use anyhow::{Context, Result};
use insteon_homekit_bridge::{config::Config, run_bridge};
use std::path::PathBuf;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "insteon_homekit_bridge=info,hap=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("Starting Insteon-HomeKit Bridge");

    // Parse command line arguments
    let args: Vec<String> = std::env::args().collect();

    let config_path = if args.len() > 1 {
        PathBuf::from(&args[1])
    } else {
        PathBuf::from("config.toml")
    };

    // Check if we should generate example config
    if args.iter().any(|arg| arg == "--generate-config") {
        generate_example_config(&config_path)?;
        return Ok(());
    }

    // Load configuration
    tracing::info!("Loading configuration from {:?}", config_path);
    let config = Config::from_file(&config_path)
        .context("Failed to load configuration. Run with --generate-config to create an example.")?;

    tracing::info!("Configuration loaded successfully");
    tracing::info!("  Serial Port: {}", config.insteon.serial_port);
    tracing::info!("  Baud Rate: {}", config.insteon.baud_rate);
    tracing::info!("  HomeKit Port: {}", config.homekit.port);
    tracing::info!("  Devices: {}", config.devices.len());

    // Run the bridge
    run_bridge(config).await?;

    Ok(())
}

/// Generate an example configuration file
fn generate_example_config(path: &PathBuf) -> Result<()> {
    tracing::info!("Generating example configuration at {:?}", path);

    let config = Config::default_example();
    config.save_to_file(path)?;

    println!("Example configuration file created at: {:?}", path);
    println!();
    println!("Please edit the configuration file to:");
    println!("  1. Set the correct serial port for your Insteon PLM");
    println!("  2. Add your Insteon devices with their addresses");
    println!("  3. Customize the HomeKit PIN if desired");
    println!();
    println!("Then run the bridge with:");
    println!("  cargo run -- {:?}", path);

    Ok(())
}
