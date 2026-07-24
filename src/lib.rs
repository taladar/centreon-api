#![doc = include_str!("../README.md")]
#![expect(
    single_use_lifetimes,
    reason = "endpoint structs hold Cow<'a, str> for cheap borrowed string parameters; the derive_builder expansion makes the lint fire even though the lifetime is used more than once"
)]

pub mod api;
pub mod config;
pub mod error;
#[cfg(test)]
mod fixture_tests;
#[cfg(test)]
mod live_tests;
pub mod search;
pub mod serde;

pub use api::{
    AllPages, AllPagesAsync, Centreon, CentreonAsync, Endpoint, EndpointParameter, NoPagination,
    Pageable, ParamValue, QueryParams, ResponsePage, ReturnsJsonResponse,
};
pub use config::{CentreonAuth, CentreonInstance};
pub use error::Error;
pub use search::{Search, SearchOperator, SortBy, SortOrder};
