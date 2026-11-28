// SPDX-License-Identifier: GPL-2.0-only

#![allow(missing_docs)]

#[path = "../crates/tfa9894/src/exports.rs"]
mod core_driver;
pub use core_driver::*;

mod control_bridge;
mod i2c_bus;
mod linux_delay;
mod playback_bridge;
