#![doc = include_str!("../README.md")]

pub mod config;
pub mod error;
pub mod serde;

pub use config::{CentreonAuth, CentreonInstance};
pub use error::Error;
