#![doc = include_str!("../README.md")]

pub mod api;
pub mod config;
pub mod error;
pub mod serde;

pub use api::{
    Centreon, CentreonAsync, Endpoint, NoPagination, Pageable, ParamValue, QueryParams,
    ReturnsJsonResponse,
};
pub use config::{CentreonAuth, CentreonInstance};
pub use error::Error;
