//! The error type for the library

use thiserror::Error;

/// Error type for centreon_api
#[derive(Debug, Error)]
pub enum Error {
    /// could not read config file
    #[error("could not read config file: {0}")]
    CouldNotReadConfigFile(std::io::Error),
    /// could not parse config
    #[error("could not parse config: {0}")]
    CouldNotParseConfig(toml::de::Error),
    /// could not parse URL in config
    #[error("could not parse URL in config: {0}")]
    CouldNotParseUrlInConfig(url::ParseError),
    /// could not build reqwest client from supplied information
    #[error("could not build reqwest client from supplied information: {0}")]
    CouldNotBuildReqwestClientFromSuppliedInformation(reqwest::Error),
    /// could not read CA certificate file
    #[error("could not read CA certificate file: {0}")]
    CouldNotReadCACertFile(std::io::Error),
    /// could not parse PEM CA certificate
    #[error("could not parse PEM CA certificate: {0}")]
    CouldNotParsePEMCACertificate(reqwest::Error),
    /// could not parse URL fragment
    #[error("could not parse URL fragment: {0}")]
    CouldNotParseUrlFragment(url::ParseError),
    /// An error occurred in the reqwest library (HTTP)
    #[error("reqwest error: {0}")]
    ReqwestError(#[from] reqwest::Error),
    /// An error occurred when serializing/deserializing JSON
    #[error("error in json serialization/deserialization: {0}")]
    SerdeJsonError(#[from] serde_path_to_error::Error<serde_json::Error>),
    /// Response body was empty so we can not deserialize it as JSON
    #[error("empty response body with status: {0}")]
    EmptyResponseBody(reqwest::StatusCode),
    /// Response body was valid JSON but not an object
    #[error("JSON but non-object response body with status: {0}")]
    NonObjectResponseBody(reqwest::StatusCode),
    /// Missing response pagination key (total, page, limit or the result wrapper key)
    #[error("JSON wrapper pagination key missing: {0}")]
    PaginationKeyMissing(String),
    /// Response pagination key has the wrong type (total, page, limit)
    #[error("JSON wrapper pagination key has an unexpected type: {0}")]
    PaginationKeyHasWrongType(String),
    /// uninitialized field in builder
    #[error("uninitialized field in builder: {0}")]
    UninitializedFieldInBuilder(#[from] derive_builder::UninitializedFieldError),
    /// login with the configured credentials failed
    #[error("login failed with status {status}: {message}")]
    LoginFailed {
        /// the HTTP status code of the login response
        status: reqwest::StatusCode,
        /// the error message returned by the Centreon API
        message: String,
    },
    /// the Centreon API returned an error response
    #[error("Centreon API error (HTTP status {status}, code {code}): {message}")]
    ApiError {
        /// the HTTP status code of the response
        status: reqwest::StatusCode,
        /// the Centreon error code from the response body
        code: i64,
        /// the error message from the response body
        message: String,
    },
    /// the Centreon API rejected the authentication token
    #[error("the Centreon API rejected the authentication token")]
    AuthTokenRejected,
    /// re-login after the authentication token expired failed
    #[error("re-login after token expiry failed: {0}")]
    ReloginFailedAfterTokenExpiry(Box<Self>),
}
