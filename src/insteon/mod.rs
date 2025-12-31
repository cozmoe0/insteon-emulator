//! Insteon Device Communication
//!
//! This module provides functionality for communicating with Insteon devices
//! through a PowerLinc Modem (PLM).

pub mod device;
pub mod manager;
pub mod protocol;

pub use device::{DeviceCategory, DeviceState, InsteonDevice};
pub use manager::InsteonManager;
pub use protocol::{Command, InsteonAddress, Plm, PlmCommand, PlmResponse};
