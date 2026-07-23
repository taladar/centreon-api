#![doc = include_str!("../README.md")]

pub mod api;
pub mod config;
pub mod error;
pub mod serde;

pub use api::{Endpoint, NoPagination, Pageable, ParamValue, QueryParams, ReturnsJsonResponse};
pub use config::{CentreonAuth, CentreonInstance};
pub use error::Error;
