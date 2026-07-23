//! Endpoint abstraction and query parameter machinery for the Centreon REST
//! API: the [Endpoint] trait implemented by every API endpoint type, the
//! marker traits [ReturnsJsonResponse], [NoPagination] and [Pageable] used to
//! select the correct client method at compile time, the
//! [QueryParams]/[ParamValue] machinery used to build URL query parameters
//! and the [Centreon] (blocking) and [CentreonAsync] client objects used to
//! actually talk to a Centreon instance

pub mod auth;

use std::borrow::Cow;
use std::str::from_utf8;
use std::sync::{Arc, PoisonError, RwLock};

use reqwest::Method;
use serde::de::DeserializeOwned;
use url::Url;

use crate::config::{CentreonAuth, CentreonInstance};

/// A trait representing a parameter value.
pub trait ParamValue<'a> {
    /// The parameter value as a string.
    fn as_value(&self) -> Cow<'a, str>;
}

impl ParamValue<'static> for bool {
    fn as_value(&self) -> Cow<'static, str> {
        if *self { "true".into() } else { "false".into() }
    }
}

impl<'a> ParamValue<'a> for &'a str {
    fn as_value(&self) -> Cow<'a, str> {
        (*self).into()
    }
}

impl ParamValue<'static> for String {
    fn as_value(&self) -> Cow<'static, str> {
        self.clone().into()
    }
}

impl<'a> ParamValue<'a> for &'a String {
    fn as_value(&self) -> Cow<'a, str> {
        (*self).into()
    }
}

/// serialize a [`Vec<T>`] where T implements [ToString] as a string
/// of comma-separated values
impl<T> ParamValue<'static> for Vec<T>
where
    T: ToString,
{
    fn as_value(&self) -> Cow<'static, str> {
        self.iter()
            .map(|e| e.to_string())
            .collect::<Vec<_>>()
            .join(",")
            .into()
    }
}

/// serialize a [`&Vec<T>`](Vec<T>) where T implements [ToString] as a string
/// of comma-separated values
impl<'a, T> ParamValue<'a> for &'a Vec<T>
where
    T: ToString,
{
    fn as_value(&self) -> Cow<'a, str> {
        self.iter()
            .map(|e| e.to_string())
            .collect::<Vec<_>>()
            .join(",")
            .into()
    }
}

impl<'a> ParamValue<'a> for Cow<'a, str> {
    fn as_value(&self) -> Self {
        self.clone()
    }
}

impl<'a> ParamValue<'a> for &'a Cow<'a, str> {
    fn as_value(&self) -> Cow<'a, str> {
        (*self).clone()
    }
}

impl ParamValue<'static> for u64 {
    fn as_value(&self) -> Cow<'static, str> {
        format!("{self}").into()
    }
}

impl ParamValue<'static> for f64 {
    fn as_value(&self) -> Cow<'static, str> {
        format!("{self}").into()
    }
}

impl ParamValue<'static> for time::OffsetDateTime {
    #[expect(
        clippy::unwrap_used,
        reason = "RFC 3339 formatting cannot fail for a fully-populated OffsetDateTime"
    )]
    fn as_value(&self) -> Cow<'static, str> {
        self.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
            .into()
    }
}

impl ParamValue<'static> for time::Date {
    #[expect(
        clippy::unwrap_used,
        reason = "a Date always has the year, month and day components the format needs"
    )]
    fn as_value(&self) -> Cow<'static, str> {
        let format = time::macros::format_description!("[year]-[month]-[day]");
        self.format(format).unwrap().into()
    }
}

/// A structure for query parameters.
#[derive(Debug, Default, Clone)]
pub struct QueryParams<'a> {
    /// the actual parameters
    params: Vec<(Cow<'a, str>, Cow<'a, str>)>,
}

impl<'a> QueryParams<'a> {
    /// Push a single parameter.
    pub fn push<'b, K, V>(&mut self, key: K, value: V) -> &mut Self
    where
        K: Into<Cow<'a, str>>,
        V: ParamValue<'b>,
        'b: 'a,
    {
        self.params.push((key.into(), value.as_value()));
        self
    }

    /// Push a single parameter if it has a value.
    pub fn push_opt<'b, K, V>(&mut self, key: K, value: Option<V>) -> &mut Self
    where
        K: Into<Cow<'a, str>>,
        V: ParamValue<'b>,
        'b: 'a,
    {
        if let Some(value) = value {
            self.params.push((key.into(), value.as_value()));
        }
        self
    }

    /// Push a set of parameters.
    pub fn extend<'b, I, K, V>(&mut self, iter: I) -> &mut Self
    where
        I: Iterator<Item = (K, V)>,
        K: Into<Cow<'a, str>>,
        V: ParamValue<'b>,
        'b: 'a,
    {
        self.params
            .extend(iter.map(|(key, value)| (key.into(), value.as_value())));
        self
    }

    /// Add the parameters to a URL.
    ///
    /// Leaves the URL untouched if there are no parameters so parameterless
    /// request URLs do not end in a trailing `?`.
    pub fn add_to_url(&self, url: &mut Url) {
        if self.params.is_empty() {
            return;
        }
        let mut pairs = url.query_pairs_mut();
        pairs.extend_pairs(self.params.iter());
    }
}

/// A trait for providing the necessary information for a single REST API endpoint.
pub trait Endpoint {
    /// The HTTP method to use for the endpoint.
    fn method(&self) -> Method;
    /// The path to the endpoint, relative to the API base URL.
    fn endpoint(&self) -> Cow<'static, str>;

    /// Query parameters for the endpoint.
    fn parameters(&self) -> QueryParams<'_> {
        QueryParams::default()
    }

    /// The body for the endpoint.
    ///
    /// Returns the `Content-Type` header value for the data as well as the
    /// data itself.
    ///
    /// # Errors
    ///
    /// The default implementation will never return an error but
    /// implementations that serialize a body may
    fn body(&self) -> Result<Option<(&'static str, Vec<u8>)>, crate::Error> {
        Ok(None)
    }
}

/// A trait to indicate that an endpoint is expected to return a JSON result
pub trait ReturnsJsonResponse {}

/// A trait to indicate that an endpoint requires pagination to yield all results
/// or in other words that the non-pagination API should not be used on it or one
/// might miss some results
#[diagnostic::on_unimplemented(
    message = "{Self} is an endpoint that either returns nothing or requires pagination, use `.ignore_response_body(&endpoint)`, `.json_response_body_page(&endpoint, page, limit)` or `.json_response_body_all_pages(&endpoint)` instead of `.json_response_body(&endpoint)`"
)]
pub trait NoPagination {}

/// A trait to indicate that an endpoint is pageable.
///
/// Centreon always wraps the list of results of a pageable endpoint in a JSON
/// object under the key `result` (with the pagination data under the key
/// `meta`), so unlike the equivalent trait in redmine-api this is a pure
/// marker trait without a method for the response wrapper key.
#[diagnostic::on_unimplemented(
    message = "{Self} is an endpoint that does not implement pagination or returns nothing, use `.ignore_response_body(&endpoint)` or `.json_response_body(&endpoint)` instead of `.json_response_body_page(&endpoint, page, limit)` or `.json_response_body_all_pages(&endpoint)`"
)]
pub trait Pageable {}

/// the JSON body Centreon returns for API error responses
#[derive(Debug, Clone, serde::Deserialize)]
struct ApiErrorBody {
    /// the Centreon error code
    code: i64,
    /// the human-readable error message
    message: String,
}

/// build the API base URL (`<instance url>/api/<version>/`) from a
/// [CentreonInstance], defaulting the version path segment to `latest`
/// if no `api_version` is configured
fn api_url_from_instance_config(config: &CentreonInstance) -> Result<Url, crate::Error> {
    let mut base = config.url.clone();
    if !base.ends_with('/') {
        base.push('/');
    }
    let base = Url::parse(&base).map_err(crate::Error::CouldNotParseUrlInConfig)?;
    let api_version = config.api_version.as_deref().unwrap_or("latest");
    base.join(&format!("api/{api_version}/"))
        .map_err(crate::Error::CouldNotParseUrlFragment)
}

/// the default headers (JSON `Content-Type` and `Accept`) sent with every request
fn default_headers() -> reqwest::header::HeaderMap {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(
        "Content-Type",
        reqwest::header::HeaderValue::from_static("application/json"),
    );
    headers.insert(
        "Accept",
        reqwest::header::HeaderValue::from_static("application/json"),
    );
    headers
}

/// read and parse the optional CA certificate configured for a [CentreonInstance]
fn ca_certificate(config: &CentreonInstance) -> Result<Option<reqwest::Certificate>, crate::Error> {
    let Some(path) = &config.ca_certificate else {
        return Ok(None);
    };
    let content = fs_err::read(path).map_err(crate::Error::CouldNotReadCACertFile)?;
    let certificate = reqwest::Certificate::from_pem(&content)
        .map_err(crate::Error::CouldNotParsePEMCACertificate)?;
    Ok(Some(certificate))
}

/// log a request body at trace level, decoding it as UTF-8 if possible
fn log_request_body(mime: &str, data: &[u8]) {
    if let Ok(request_body) = from_utf8(data) {
        tracing::trace!("Request body (Content-Type: {mime}):\n{request_body}");
    } else {
        tracing::trace!(
            "Request body (Content-Type: {mime}) could not be parsed as UTF-8:\n{data:?}"
        );
    }
}

/// log a response body at trace level, decoding it as UTF-8 if possible
fn log_response_body(response_body: &[u8]) {
    if let Ok(response_body) = from_utf8(response_body) {
        tracing::trace!("Response body:\n{response_body}");
    } else {
        tracing::trace!("Response body could not be parsed as UTF-8:\n{response_body:?}");
    }
}

/// map an [`crate::Error::ApiError`] returned by the login endpoint to the
/// more specific [`crate::Error::LoginFailed`], leaving other errors untouched
fn login_error(e: crate::Error) -> crate::Error {
    match e {
        crate::Error::ApiError {
            status, message, ..
        } => crate::Error::LoginFailed { status, message },
        other => other,
    }
}

/// turn a non-2xx response status and body into [`crate::Error::ApiError`]
///
/// Centreon error responses have a JSON body of the form
/// `{"code": ..., "message": ...}`; if the body does not parse as that shape
/// the HTTP status code is used as the code and the raw body (or the status
/// canonical reason for empty bodies) as the message instead
fn error_response(status: reqwest::StatusCode, response_body: &[u8]) -> crate::Error {
    if let Ok(body) = serde_json::from_slice::<ApiErrorBody>(response_body) {
        crate::Error::ApiError {
            status,
            code: body.code,
            message: body.message,
        }
    } else {
        let message = if response_body.is_empty() {
            status.canonical_reason().unwrap_or("").to_string()
        } else {
            String::from_utf8_lossy(response_body).into_owned()
        };
        crate::Error::ApiError {
            status,
            code: i64::from(status.as_u16()),
            message,
        }
    }
}

/// deserialize a 2xx JSON response body via [serde_path_to_error] and log the
/// offending fragment of the response on failure
fn parse_json_response_body<R>(response_body: &[u8]) -> Result<R, crate::Error>
where
    R: DeserializeOwned + std::fmt::Debug,
{
    let jd = &mut serde_json::Deserializer::from_slice(response_body);
    match serde_path_to_error::deserialize(jd) {
        Ok(parsed_response_body) => {
            tracing::trace!("Parsed response body:\n{parsed_response_body:#?}");
            Ok(parsed_response_body)
        }
        Err(e) => {
            let path = e.path();
            tracing::error!("Parsing failed at path {path}: {}", e.inner());
            if let Ok(mut fragment) = serde_json::from_slice::<serde_json::Value>(response_body) {
                for segment in path {
                    let next = match (&fragment, segment) {
                        (
                            serde_json::Value::Array(values),
                            serde_path_to_error::Segment::Seq { index },
                        ) => values.get(*index).cloned(),
                        (
                            serde_json::Value::Object(members),
                            serde_path_to_error::Segment::Map { key },
                        ) => members.get(key).cloned(),
                        _ => None,
                    };
                    if let Some(next) = next {
                        fragment = next;
                    } else {
                        // if we can not find the element serde_path_to_error
                        // references fall back to just returning the error
                        return Err(e.into());
                    }
                }
                tracing::error!("Value in the location the path references is: {fragment}");
            }
            Err(e.into())
        }
    }
}

/// the runtime client object for a Centreon instance (blocking variant)
#[derive(Debug, Clone)]
pub struct Centreon {
    /// the HTTP client to use
    client: reqwest::blocking::Client,
    /// the base URL for the Centreon API, including the `api/<version>/`
    /// path components
    api_url: Url,
    /// the authentication information from the instance configuration
    auth: CentreonAuth,
    /// the cached session token, shared between clones of this client
    ///
    /// this is a std [RwLock] (not an async-aware one) and its guard is
    /// never held across an await
    token: Arc<RwLock<Option<String>>>,
}

impl Centreon {
    /// create a new [Centreon] client from a config that was either manually
    /// created or previously loaded via [CentreonInstance::from_config_file]
    ///
    /// # Errors
    ///
    /// this fails if the URL in the configuration can not be parsed or the
    /// CA certificate file mentioned in the configuration can not be found
    /// or parsed
    pub fn from_instance_config(config: &CentreonInstance) -> Result<Self, crate::Error> {
        let client_builder = reqwest::blocking::ClientBuilder::new()
            .user_agent(concat!(
                env!("CARGO_PKG_NAME"),
                "/",
                env!("CARGO_PKG_VERSION")
            ))
            .default_headers(default_headers());
        let client_builder = if let Some(ca_certificate) = ca_certificate(config)? {
            client_builder.tls_certs_only([ca_certificate])
        } else {
            client_builder
        };
        let client = client_builder
            .build()
            .map_err(crate::Error::CouldNotBuildReqwestClientFromSuppliedInformation)?;
        Ok(Self {
            client,
            api_url: api_url_from_instance_config(config)?,
            auth: config.auth.clone(),
            token: Arc::new(RwLock::new(None)),
        })
    }

    /// create a new [Centreon] client from a TOML config file
    ///
    /// # Errors
    ///
    /// this fails if the configuration file can not be found or parsed, the
    /// URL in the configuration can not be parsed or the CA certificate file
    /// mentioned in the configuration can not be found or parsed
    pub fn from_config_file(path: &std::path::Path) -> Result<Self, crate::Error> {
        let config = CentreonInstance::from_config_file(path)?;
        Self::from_instance_config(&config)
    }

    /// the common choke point all REST API calls go through, shared logic
    /// between the methods below which differ in how they parse the response
    /// body and how often they call this
    fn rest(
        &self,
        method: Method,
        endpoint: &str,
        parameters: QueryParams<'_>,
        mime_type_and_body: Option<(&'static str, Vec<u8>)>,
    ) -> Result<(reqwest::StatusCode, bytes::Bytes), crate::Error> {
        let mut url = self
            .api_url
            .join(endpoint)
            .map_err(crate::Error::CouldNotParseUrlFragment)?;
        parameters.add_to_url(&mut url);
        tracing::debug!(%url, %method, "Calling Centreon");
        let req = self.client.request(method.clone(), url.clone());
        let token = self
            .token
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let req = if let Some(token) = token {
            req.header("X-AUTH-TOKEN", token)
        } else {
            req
        };
        let req = if let Some((mime, data)) = mime_type_and_body {
            log_request_body(mime, &data);
            req.header("Content-Type", mime).body(data)
        } else {
            req
        };
        let result = req.send();
        if let Err(ref e) = result {
            tracing::error!(%url, %method, "Centreon send error: {e:?}");
        }
        let result = result?;
        let status = result.status();
        let response_body = result.bytes()?;
        log_response_body(&response_body);
        if !status.is_success() {
            tracing::error!(%url, %method, "Centreon status error: {status:?}");
            return Err(error_response(status, &response_body));
        }
        Ok((status, response_body))
    }

    /// use this with endpoints that have no response body, e.g. those just
    /// deleting a Centreon object
    ///
    /// # Errors
    ///
    /// this can return an error if the endpoint returns an error when creating
    /// the request body, when the web request fails or when the Centreon API
    /// returns an error response
    pub fn ignore_response_body<E>(&self, endpoint: &E) -> Result<(), crate::Error>
    where
        E: Endpoint,
    {
        let method = endpoint.method();
        let path = endpoint.endpoint();
        let parameters = endpoint.parameters();
        let mime_type_and_body = endpoint.body()?;
        self.rest(method, &path, parameters, mime_type_and_body)?;
        Ok(())
    }

    /// use this with endpoints which return a JSON response but do not support
    /// pagination
    ///
    /// # Errors
    ///
    /// this can return an error if the endpoint returns an error when creating
    /// the request body, when the web request fails, when the Centreon API
    /// returns an error response or when the response can not be parsed as a
    /// JSON object into the result type
    pub fn json_response_body<E, R>(&self, endpoint: &E) -> Result<R, crate::Error>
    where
        E: Endpoint + ReturnsJsonResponse + NoPagination,
        R: DeserializeOwned + std::fmt::Debug,
    {
        let method = endpoint.method();
        let path = endpoint.endpoint();
        let parameters = endpoint.parameters();
        let mime_type_and_body = endpoint.body()?;
        let (status, response_body) = self.rest(method, &path, parameters, mime_type_and_body)?;
        if response_body.is_empty() {
            Err(crate::Error::EmptyResponseBody(status))
        } else {
            parse_json_response_body(&response_body)
        }
    }

    /// explicitly log in and store the session token in the shared token cache
    ///
    /// for [CentreonAuth::Credentials] this calls the `POST login` endpoint
    /// and caches the returned session token, for [CentreonAuth::StaticToken]
    /// this just caches the configured token without any network traffic
    ///
    /// # Errors
    ///
    /// this can return an error if the web request fails or if the Centreon
    /// API rejects the configured credentials
    /// ([`crate::Error::LoginFailed`])
    pub fn login(&self) -> Result<(), crate::Error> {
        let token = match &self.auth {
            CentreonAuth::Credentials { username, password } => {
                let endpoint = auth::Login::builder()
                    .login(username.as_str())
                    .password(password.as_str())
                    .build()?;
                let response: auth::LoginResponse =
                    self.json_response_body(&endpoint).map_err(login_error)?;
                response.security.token
            }
            CentreonAuth::StaticToken { token } => token.clone(),
        };
        *self.token.write().unwrap_or_else(PoisonError::into_inner) = Some(token);
        Ok(())
    }

    /// explicitly log out, deleting the session token on the server
    ///
    /// the shared token cache is cleared even if the logout request fails,
    /// e.g. because the session token had already expired
    ///
    /// # Errors
    ///
    /// this can return an error if the web request fails or when the Centreon
    /// API returns an error response, e.g. when no valid session token was
    /// cached
    pub fn logout(&self) -> Result<(), crate::Error> {
        let result: Result<auth::LogoutResponse, crate::Error> =
            self.json_response_body(&auth::Logout);
        *self.token.write().unwrap_or_else(PoisonError::into_inner) = None;
        result.map(|_| ())
    }
}

/// the runtime client object for a Centreon instance (async variant)
#[derive(Debug, Clone)]
pub struct CentreonAsync {
    /// the HTTP client to use
    client: reqwest::Client,
    /// the base URL for the Centreon API, including the `api/<version>/`
    /// path components
    api_url: Url,
    /// the authentication information from the instance configuration
    auth: CentreonAuth,
    /// the cached session token, shared between clones of this client
    ///
    /// this is a std [RwLock] (not an async-aware one) and its guard is
    /// never held across an await
    token: Arc<RwLock<Option<String>>>,
}

impl CentreonAsync {
    /// create a new [CentreonAsync] client from a config that was either
    /// manually created or previously loaded via
    /// [CentreonInstance::from_config_file]
    ///
    /// # Errors
    ///
    /// this fails if the URL in the configuration can not be parsed or the
    /// CA certificate file mentioned in the configuration can not be found
    /// or parsed
    pub fn from_instance_config(config: &CentreonInstance) -> Result<Self, crate::Error> {
        let client_builder = reqwest::ClientBuilder::new()
            .user_agent(concat!(
                env!("CARGO_PKG_NAME"),
                "/",
                env!("CARGO_PKG_VERSION")
            ))
            .default_headers(default_headers());
        let client_builder = if let Some(ca_certificate) = ca_certificate(config)? {
            client_builder.tls_certs_only([ca_certificate])
        } else {
            client_builder
        };
        let client = client_builder
            .build()
            .map_err(crate::Error::CouldNotBuildReqwestClientFromSuppliedInformation)?;
        Ok(Self {
            client,
            api_url: api_url_from_instance_config(config)?,
            auth: config.auth.clone(),
            token: Arc::new(RwLock::new(None)),
        })
    }

    /// create a new [CentreonAsync] client from a TOML config file
    ///
    /// # Errors
    ///
    /// this fails if the configuration file can not be found or parsed, the
    /// URL in the configuration can not be parsed or the CA certificate file
    /// mentioned in the configuration can not be found or parsed
    pub fn from_config_file(path: &std::path::Path) -> Result<Self, crate::Error> {
        let config = CentreonInstance::from_config_file(path)?;
        Self::from_instance_config(&config)
    }

    /// the common choke point all REST API calls go through, shared logic
    /// between the methods below which differ in how they parse the response
    /// body and how often they call this
    async fn rest(
        &self,
        method: Method,
        endpoint: &str,
        parameters: QueryParams<'_>,
        mime_type_and_body: Option<(&'static str, Vec<u8>)>,
    ) -> Result<(reqwest::StatusCode, bytes::Bytes), crate::Error> {
        let mut url = self
            .api_url
            .join(endpoint)
            .map_err(crate::Error::CouldNotParseUrlFragment)?;
        parameters.add_to_url(&mut url);
        tracing::debug!(%url, %method, "Calling Centreon");
        let req = self.client.request(method.clone(), url.clone());
        let token = self
            .token
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let req = if let Some(token) = token {
            req.header("X-AUTH-TOKEN", token)
        } else {
            req
        };
        let req = if let Some((mime, data)) = mime_type_and_body {
            log_request_body(mime, &data);
            req.header("Content-Type", mime).body(data)
        } else {
            req
        };
        let result = req.send().await;
        if let Err(ref e) = result {
            tracing::error!(%url, %method, "Centreon send error: {e:?}");
        }
        let result = result?;
        let status = result.status();
        let response_body = result.bytes().await?;
        log_response_body(&response_body);
        if !status.is_success() {
            tracing::error!(%url, %method, "Centreon status error: {status:?}");
            return Err(error_response(status, &response_body));
        }
        Ok((status, response_body))
    }

    /// use this with endpoints that have no response body, e.g. those just
    /// deleting a Centreon object
    ///
    /// # Errors
    ///
    /// this can return an error if the endpoint returns an error when creating
    /// the request body, when the web request fails or when the Centreon API
    /// returns an error response
    #[expect(
        clippy::future_not_send,
        reason = "Endpoint implementations are not required to be Sync; callers that need a Send future can add their own bounds"
    )]
    pub async fn ignore_response_body<E>(&self, endpoint: &E) -> Result<(), crate::Error>
    where
        E: Endpoint,
    {
        let method = endpoint.method();
        let path = endpoint.endpoint();
        let parameters = endpoint.parameters();
        let mime_type_and_body = endpoint.body()?;
        self.rest(method, &path, parameters, mime_type_and_body)
            .await?;
        Ok(())
    }

    /// use this with endpoints which return a JSON response but do not support
    /// pagination
    ///
    /// # Errors
    ///
    /// this can return an error if the endpoint returns an error when creating
    /// the request body, when the web request fails, when the Centreon API
    /// returns an error response or when the response can not be parsed as a
    /// JSON object into the result type
    #[expect(
        clippy::future_not_send,
        reason = "Endpoint implementations are not required to be Sync; callers that need a Send future can add their own bounds"
    )]
    pub async fn json_response_body<E, R>(&self, endpoint: &E) -> Result<R, crate::Error>
    where
        E: Endpoint + ReturnsJsonResponse + NoPagination,
        R: DeserializeOwned + std::fmt::Debug,
    {
        let method = endpoint.method();
        let path = endpoint.endpoint();
        let parameters = endpoint.parameters();
        let mime_type_and_body = endpoint.body()?;
        let (status, response_body) = self
            .rest(method, &path, parameters, mime_type_and_body)
            .await?;
        if response_body.is_empty() {
            Err(crate::Error::EmptyResponseBody(status))
        } else {
            parse_json_response_body(&response_body)
        }
    }

    /// explicitly log in and store the session token in the shared token cache
    ///
    /// for [CentreonAuth::Credentials] this calls the `POST login` endpoint
    /// and caches the returned session token, for [CentreonAuth::StaticToken]
    /// this just caches the configured token without any network traffic
    ///
    /// # Errors
    ///
    /// this can return an error if the web request fails or if the Centreon
    /// API rejects the configured credentials
    /// ([`crate::Error::LoginFailed`])
    pub async fn login(&self) -> Result<(), crate::Error> {
        let token = match &self.auth {
            CentreonAuth::Credentials { username, password } => {
                let endpoint = auth::Login::builder()
                    .login(username.as_str())
                    .password(password.as_str())
                    .build()?;
                let response: auth::LoginResponse = self
                    .json_response_body(&endpoint)
                    .await
                    .map_err(login_error)?;
                response.security.token
            }
            CentreonAuth::StaticToken { token } => token.clone(),
        };
        *self.token.write().unwrap_or_else(PoisonError::into_inner) = Some(token);
        Ok(())
    }

    /// explicitly log out, deleting the session token on the server
    ///
    /// the shared token cache is cleared even if the logout request fails,
    /// e.g. because the session token had already expired
    ///
    /// # Errors
    ///
    /// this can return an error if the web request fails or when the Centreon
    /// API returns an error response, e.g. when no valid session token was
    /// cached
    pub async fn logout(&self) -> Result<(), crate::Error> {
        let result: Result<auth::LogoutResponse, crate::Error> =
            self.json_response_body(&auth::Logout).await;
        *self.token.write().unwrap_or_else(PoisonError::into_inner) = None;
        result.map(|_| ())
    }
}

#[cfg(test)]
mod test {
    use super::{Endpoint, ParamValue as _, QueryParams};
    use pretty_assertions::assert_eq;
    use reqwest::Method;
    use std::borrow::Cow;
    use std::error::Error;
    use time::macros::{date, datetime};

    /// a dummy endpoint to test the [Endpoint] default implementations
    #[derive(Debug)]
    struct DummyEndpoint;

    impl Endpoint for DummyEndpoint {
        fn method(&self) -> Method {
            Method::GET
        }

        fn endpoint(&self) -> Cow<'static, str> {
            "monitoring/hosts".into()
        }
    }

    #[test]
    fn test_bool_param_value() {
        assert_eq!(true.as_value(), "true");
        assert_eq!(false.as_value(), "false");
    }

    #[test]
    fn test_string_param_values() {
        assert_eq!("foo".as_value(), "foo");
        assert_eq!("foo".to_string().as_value(), "foo");
        let owned = "foo".to_string();
        let borrowed: &String = &owned;
        assert_eq!(borrowed.as_value(), "foo");
        assert_eq!(Cow::Borrowed("foo").as_value(), "foo");
    }

    #[test]
    fn test_numeric_param_values() {
        assert_eq!(42u64.as_value(), "42");
        assert_eq!(1.5f64.as_value(), "1.5");
    }

    #[test]
    fn test_vec_param_value() {
        assert_eq!(vec![1u64, 2, 3].as_value(), "1,2,3");
        let owned = vec![1u64, 2, 3];
        let borrowed: &Vec<u64> = &owned;
        assert_eq!(borrowed.as_value(), "1,2,3");
    }

    #[test]
    fn test_datetime_param_values() {
        assert_eq!(
            datetime!(2024-01-15 09:30:00 UTC).as_value(),
            "2024-01-15T09:30:00Z"
        );
        assert_eq!(date!(2024 - 01 - 15).as_value(), "2024-01-15");
    }

    #[test]
    fn test_query_params_add_to_url() -> Result<(), Box<dyn Error>> {
        let mut url = url::Url::parse("https://example.com/centreon/api/latest/monitoring/hosts")?;
        let mut params = QueryParams::default();
        params.push("limit", 10u64);
        params.push_opt("page", Some(2u64));
        params.push_opt("search", None::<u64>);
        params.add_to_url(&mut url);
        assert_eq!(
            url.as_str(),
            "https://example.com/centreon/api/latest/monitoring/hosts?limit=10&page=2"
        );
        Ok(())
    }

    #[test]
    fn test_query_params_extend() -> Result<(), Box<dyn Error>> {
        let mut url = url::Url::parse("https://example.com/centreon/api/latest/monitoring/hosts")?;
        let mut params = QueryParams::default();
        params.extend(vec![("a", "1"), ("b", "2")].into_iter());
        params.add_to_url(&mut url);
        assert_eq!(
            url.as_str(),
            "https://example.com/centreon/api/latest/monitoring/hosts?a=1&b=2"
        );
        Ok(())
    }

    /// a config for a Centreon instance used in the client construction tests
    fn test_instance_config() -> crate::config::CentreonInstance {
        crate::config::CentreonInstance {
            url: "https://centreon.example.com".to_string(),
            api_version: None,
            ca_certificate: None,
            auth: crate::config::CentreonAuth::StaticToken {
                token: "some-token".to_string(),
            },
        }
    }

    #[test]
    fn test_api_url_from_instance_config() -> Result<(), Box<dyn Error>> {
        let mut config = test_instance_config();
        assert_eq!(
            super::api_url_from_instance_config(&config)?.as_str(),
            "https://centreon.example.com/api/latest/"
        );
        config.url = "https://centreon.example.com/centreon/".to_string();
        config.api_version = Some("24.10".to_string());
        assert_eq!(
            super::api_url_from_instance_config(&config)?.as_str(),
            "https://centreon.example.com/centreon/api/24.10/"
        );
        Ok(())
    }

    #[test]
    fn test_clients_from_instance_config() -> Result<(), Box<dyn Error>> {
        let config = test_instance_config();
        let client = super::Centreon::from_instance_config(&config)?;
        assert_eq!(
            client.api_url.as_str(),
            "https://centreon.example.com/api/latest/"
        );
        let client = super::CentreonAsync::from_instance_config(&config)?;
        assert_eq!(
            client.api_url.as_str(),
            "https://centreon.example.com/api/latest/"
        );
        Ok(())
    }

    #[test]
    fn test_login_with_static_token_populates_shared_cache() -> Result<(), Box<dyn Error>> {
        let config = test_instance_config();
        let client = super::Centreon::from_instance_config(&config)?;
        let clone = client.clone();
        client.login()?;
        let cached = clone
            .token
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        assert_eq!(
            cached,
            Some("some-token".to_string()),
            "login with a static token should populate the token cache shared with clones"
        );
        Ok(())
    }

    #[test]
    fn test_login_error_maps_api_error_to_login_failed() -> Result<(), Box<dyn Error>> {
        let error = super::login_error(crate::Error::ApiError {
            status: reqwest::StatusCode::UNAUTHORIZED,
            code: 401,
            message: "Invalid credentials".to_string(),
        });
        match error {
            crate::Error::LoginFailed { status, message } => {
                assert_eq!(status, reqwest::StatusCode::UNAUTHORIZED);
                assert_eq!(message, "Invalid credentials");
            }
            other => return Err(format!("expected LoginFailed, got {other:?}").into()),
        }
        let error = super::login_error(crate::Error::EmptyResponseBody(reqwest::StatusCode::OK));
        match error {
            crate::Error::EmptyResponseBody(_) => {}
            other => return Err(format!("expected EmptyResponseBody, got {other:?}").into()),
        }
        Ok(())
    }

    #[test]
    fn test_error_response_parses_api_error_body() -> Result<(), Box<dyn Error>> {
        let error = super::error_response(
            reqwest::StatusCode::FORBIDDEN,
            br#"{"code": 403, "message": "Access denied"}"#,
        );
        match error {
            crate::Error::ApiError {
                status,
                code,
                message,
            } => {
                assert_eq!(status, reqwest::StatusCode::FORBIDDEN);
                assert_eq!(code, 403);
                assert_eq!(message, "Access denied");
            }
            other => return Err(format!("expected ApiError, got {other:?}").into()),
        }
        Ok(())
    }

    #[test]
    fn test_error_response_falls_back_for_non_json_body() -> Result<(), Box<dyn Error>> {
        let error = super::error_response(reqwest::StatusCode::BAD_GATEWAY, b"upstream broken");
        match error {
            crate::Error::ApiError {
                status,
                code,
                message,
            } => {
                assert_eq!(status, reqwest::StatusCode::BAD_GATEWAY);
                assert_eq!(code, 502);
                assert_eq!(message, "upstream broken");
            }
            other => return Err(format!("expected ApiError, got {other:?}").into()),
        }
        Ok(())
    }

    #[test]
    fn test_error_response_falls_back_for_empty_body() -> Result<(), Box<dyn Error>> {
        let error = super::error_response(reqwest::StatusCode::NOT_FOUND, b"");
        match error {
            crate::Error::ApiError {
                status,
                code,
                message,
            } => {
                assert_eq!(status, reqwest::StatusCode::NOT_FOUND);
                assert_eq!(code, 404);
                assert_eq!(message, "Not Found");
            }
            other => return Err(format!("expected ApiError, got {other:?}").into()),
        }
        Ok(())
    }

    #[test]
    fn test_parse_json_response_body() -> Result<(), Box<dyn Error>> {
        let parsed: serde_json::Value =
            super::parse_json_response_body(br#"{"result": [1, 2, 3]}"#)?;
        assert_eq!(parsed, serde_json::json!({"result": [1, 2, 3]}));
        let failed: Result<Vec<u64>, _> =
            super::parse_json_response_body(br#"{"result": [1, 2, 3]}"#);
        match failed {
            Err(crate::Error::SerdeJsonError(_)) => {}
            other => return Err(format!("expected SerdeJsonError, got {other:?}").into()),
        }
        Ok(())
    }

    #[test]
    fn test_endpoint_defaults() -> Result<(), Box<dyn Error>> {
        let endpoint = DummyEndpoint;
        assert_eq!(endpoint.method(), Method::GET);
        assert_eq!(endpoint.endpoint(), "monitoring/hosts");
        let mut url = url::Url::parse("https://example.com/centreon/api/latest/monitoring/hosts")?;
        endpoint.parameters().add_to_url(&mut url);
        assert_eq!(url.query(), None, "default parameters should be empty");
        assert!(
            endpoint.body()?.is_none(),
            "default body should be empty and not an error"
        );
        Ok(())
    }
}
