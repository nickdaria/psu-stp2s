#![no_std]
#![doc = include_str!("../README.md")]
//! SKY TOPPOWER STP2S register-level driver.
mod device;
pub mod registers;
mod types;
pub use commkit_modbus::HoldingRegisters;
pub use device::{Error, Stp2s};
pub use types::*;
