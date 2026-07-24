//! Endpoint abstraction and query parameter machinery for the Centreon REST
//! API: the [Endpoint] trait implemented by every API endpoint type, the
//! marker traits [ReturnsJsonResponse], [NoPagination] and [Pageable] used to
//! select the correct client method at compile time, the
//! [QueryParams]/[ParamValue] machinery used to build URL query parameters
//! and the [Centreon] (blocking) and [CentreonAsync] client objects used to
//! actually talk to a Centreon instance

pub mod auth;
pub mod configuration;
pub mod monitoring;
pub mod platform;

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

/// Return value of the paginating request methods, one page of results
/// together with the pagination data Centreon returned in the `meta` object
#[derive(Debug, Clone)]
pub struct ResponsePage<T> {
    /// the values in the `result` array, deserialized into a caller-provided
    /// type
    pub values: Vec<T>,
    /// the 1-based page number this page is for
    pub page: u64,
    /// the page size limit used for this page
    pub limit: u64,
    /// the total number of values across all pages
    pub total: u64,
}

/// the fixed page size used by the `json_response_body_all_pages` methods
const ALL_PAGES_LIMIT: u64 = 100;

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
pub(crate) fn parse_json_response_body<R>(response_body: &[u8]) -> Result<R, crate::Error>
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

/// extract a u64 pagination value from the `meta` object of a pageable
/// response
fn pagination_meta_u64(
    meta: &serde_json::Map<String, serde_json::Value>,
    key: &str,
) -> Result<u64, crate::Error> {
    meta.get(key)
        .ok_or_else(|| crate::Error::PaginationKeyMissing(key.to_string()))?
        .as_u64()
        .ok_or_else(|| crate::Error::PaginationKeyHasWrongType(key.to_string()))
}

/// parse the `{"result": [...], "meta": {...}}` wrapper Centreon returns for
/// pageable endpoints into a [ResponsePage]
pub(crate) fn parse_pageable_response_body<R>(
    status: reqwest::StatusCode,
    response_body: &[u8],
) -> Result<ResponsePage<R>, crate::Error>
where
    R: DeserializeOwned + std::fmt::Debug,
{
    if response_body.is_empty() {
        return Err(crate::Error::EmptyResponseBody(status));
    }
    let wrapper: serde_json::Value = parse_json_response_body(response_body)?;
    let Some(wrapper) = wrapper.as_object() else {
        return Err(crate::Error::NonObjectResponseBody(status));
    };
    let meta = wrapper
        .get("meta")
        .ok_or_else(|| crate::Error::PaginationKeyMissing("meta".to_string()))?
        .as_object()
        .ok_or_else(|| crate::Error::PaginationKeyHasWrongType("meta".to_string()))?;
    let page = pagination_meta_u64(meta, "page")?;
    let limit = pagination_meta_u64(meta, "limit")?;
    let total = pagination_meta_u64(meta, "total")?;
    let values = wrapper
        .get("result")
        .ok_or_else(|| crate::Error::PaginationKeyMissing("result".to_string()))?;
    let values: Vec<R> = serde_path_to_error::deserialize(values.clone())?;
    tracing::trace!(%page, %limit, %total, "Parsed response page values:\n{values:#?}");
    Ok(ResponsePage {
        values,
        page,
        limit,
        total,
    })
}

/// the runtime client object for a Centreon instance (blocking variant)
///
/// all request methods lazily log in when no session token is cached yet
/// and, since Centreon session tokens idle-expire after about an hour,
/// re-login and retry the request exactly once when it is rejected with a
/// 401 or 403 status
///
/// with a [CentreonAuth::StaticToken] no login happens at all and a 401 or
/// 403 response is surfaced as [`crate::Error::AuthTokenRejected`] without
/// any retry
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

    /// perform a single HTTP request, attaching the given session token (if
    /// any) as the `X-AUTH-TOKEN` header, without consulting the token cache
    /// and without any lazy login or retry logic
    fn rest_single_attempt(
        &self,
        method: Method,
        endpoint: &str,
        parameters: &QueryParams<'_>,
        mime_type_and_body: Option<(&'static str, Vec<u8>)>,
        token: Option<&str>,
    ) -> Result<(reqwest::StatusCode, bytes::Bytes), crate::Error> {
        let mut url = self
            .api_url
            .join(endpoint)
            .map_err(crate::Error::CouldNotParseUrlFragment)?;
        parameters.add_to_url(&mut url);
        tracing::debug!(%url, %method, "Calling Centreon");
        let req = self.client.request(method.clone(), url.clone());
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

    /// the common choke point all REST API calls go through, shared logic
    /// between the methods below which differ in how they parse the response
    /// body and how often they call this
    ///
    /// this ensures a session token is available (lazily logging in if the
    /// cache is empty), attaches it as the `X-AUTH-TOKEN` header and, since
    /// Centreon deletes session tokens that have been idle for about an
    /// hour, invalidates the cached token when the response status is 401 or
    /// 403, logs in again and retries the request exactly once
    ///
    /// with a [CentreonAuth::StaticToken] there are no credentials to log in
    /// with, so a 401 or 403 response is surfaced as
    /// [`crate::Error::AuthTokenRejected`] without any retry instead
    fn rest(
        &self,
        method: Method,
        endpoint: &str,
        parameters: QueryParams<'_>,
        mime_type_and_body: Option<(&'static str, Vec<u8>)>,
    ) -> Result<(reqwest::StatusCode, bytes::Bytes), crate::Error> {
        let token = self.ensure_token()?;
        let first_attempt = self.rest_single_attempt(
            method.clone(),
            endpoint,
            &parameters,
            mime_type_and_body.clone(),
            Some(&token),
        );
        match first_attempt {
            Err(crate::Error::ApiError { status, .. })
                if status == reqwest::StatusCode::UNAUTHORIZED
                    || status == reqwest::StatusCode::FORBIDDEN =>
            {
                if matches!(self.auth, CentreonAuth::StaticToken { .. }) {
                    tracing::error!(
                        "Centreon rejected the configured static token (status {status})"
                    );
                    return Err(crate::Error::AuthTokenRejected);
                }
                tracing::debug!(
                    "Centreon rejected the session token (status {status}), logging in again and retrying the request once"
                );
                {
                    let mut cache = self.token.write().unwrap_or_else(PoisonError::into_inner);
                    // only invalidate the token we used, another clone of
                    // this client might have refreshed the cache already
                    if cache.as_deref() == Some(token.as_str()) {
                        *cache = None;
                    }
                }
                let token = self
                    .ensure_token()
                    .map_err(|e| crate::Error::ReloginFailedAfterTokenExpiry(Box::new(e)))?;
                self.rest_single_attempt(
                    method,
                    endpoint,
                    &parameters,
                    mime_type_and_body,
                    Some(&token),
                )
            }
            other => other,
        }
    }

    /// return the cached session token, lazily logging in first to populate
    /// the cache if it is empty
    ///
    /// # Errors
    ///
    /// this can return an error if the cache is empty and logging in fails
    fn ensure_token(&self) -> Result<String, crate::Error> {
        let cached = self
            .token
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(token) = cached {
            Ok(token)
        } else {
            self.login_and_cache()
        }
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

    /// use this to get a single page of the results of a paginating
    /// endpoint, requesting the given 1-based page number with the given
    /// page size limit
    ///
    /// # Errors
    ///
    /// this can return an error if the endpoint returns an error when creating
    /// the request body, when the web request fails, when the Centreon API
    /// returns an error response, when the pagination wrapper or one of its
    /// keys is missing or has an unexpected type or when the values can not
    /// be parsed as the result type
    pub fn json_response_body_page<E, R>(
        &self,
        endpoint: &E,
        page: u64,
        limit: u64,
    ) -> Result<ResponsePage<R>, crate::Error>
    where
        E: Endpoint + ReturnsJsonResponse + Pageable,
        R: DeserializeOwned + std::fmt::Debug,
    {
        let method = endpoint.method();
        let path = endpoint.endpoint();
        let mut parameters = endpoint.parameters();
        parameters.push("page", page);
        parameters.push("limit", limit);
        let mime_type_and_body = endpoint.body()?;
        let (status, response_body) = self.rest(method, &path, parameters, mime_type_and_body)?;
        parse_pageable_response_body(status, &response_body)
    }

    /// use this to get the complete results of a paginating endpoint,
    /// requesting consecutive pages of `ALL_PAGES_LIMIT` (100) values each until
    /// the total reported by Centreon has been fetched
    ///
    /// # Errors
    ///
    /// this can return an error if the endpoint returns an error when creating
    /// the request body, when any of the web requests fails, when the Centreon
    /// API returns an error response, when the pagination wrapper or one of
    /// its keys is missing or has an unexpected type or when the values can
    /// not be parsed as the result type
    pub fn json_response_body_all_pages<E, R>(&self, endpoint: &E) -> Result<Vec<R>, crate::Error>
    where
        E: Endpoint + ReturnsJsonResponse + Pageable,
        R: DeserializeOwned + std::fmt::Debug,
    {
        let method = endpoint.method();
        let path = endpoint.endpoint();
        let mut page: u64 = 1;
        let mut total_results = vec![];
        loop {
            let mut parameters = endpoint.parameters();
            parameters.push("page", page);
            parameters.push("limit", ALL_PAGES_LIMIT);
            let mime_type_and_body = endpoint.body()?;
            let (status, response_body) =
                self.rest(method.clone(), &path, parameters, mime_type_and_body)?;
            let response_page: ResponsePage<R> =
                parse_pageable_response_body(status, &response_body)?;
            total_results.extend(response_page.values);
            // deliberately use the requested page number and limit, not the
            // values echoed in the response meta, so a server echoing
            // unexpected values can not cause an endless loop
            if page.saturating_mul(ALL_PAGES_LIMIT) >= response_page.total {
                break;
            }
            page = page.saturating_add(1);
        }
        Ok(total_results)
    }

    /// use this to consume the complete results of a paginating endpoint
    /// lazily as an [Iterator], requesting consecutive pages of
    /// `ALL_PAGES_LIMIT` (100) values each on demand as the iterator is
    /// advanced
    ///
    /// errors are yielded as [Err] items; after an [Err] item the iterator
    /// can be advanced again to retry the failed page request
    pub const fn json_response_body_all_pages_iter<'a, 'e, 'i, E, R>(
        &'a self,
        endpoint: &'e E,
    ) -> AllPages<'i, E, R>
    where
        E: Endpoint + ReturnsJsonResponse + Pageable,
        R: DeserializeOwned + std::fmt::Debug,
        'a: 'i,
        'e: 'i,
    {
        AllPages::new(self, endpoint)
    }

    /// single-attempt variant of [Self::json_response_body] that attaches
    /// the given session token (if any) instead of consulting the token
    /// cache and never logs in or retries, used by [Self::login] and
    /// [Self::logout] which manage the token cache themselves
    fn json_response_body_single_attempt<E, R>(
        &self,
        endpoint: &E,
        token: Option<&str>,
    ) -> Result<R, crate::Error>
    where
        E: Endpoint + ReturnsJsonResponse + NoPagination,
        R: DeserializeOwned + std::fmt::Debug,
    {
        let method = endpoint.method();
        let path = endpoint.endpoint();
        let parameters = endpoint.parameters();
        let mime_type_and_body = endpoint.body()?;
        let (status, response_body) =
            self.rest_single_attempt(method, &path, &parameters, mime_type_and_body, token)?;
        if response_body.is_empty() {
            Err(crate::Error::EmptyResponseBody(status))
        } else {
            parse_json_response_body(&response_body)
        }
    }

    /// log in with the configured authentication information, store the
    /// fresh session token in the shared token cache and return it
    ///
    /// # Errors
    ///
    /// this can return an error if the web request fails or if the Centreon
    /// API rejects the configured credentials
    /// ([`crate::Error::LoginFailed`])
    fn login_and_cache(&self) -> Result<String, crate::Error> {
        let token = match &self.auth {
            CentreonAuth::Credentials { username, password } => {
                let endpoint = auth::Login::builder()
                    .login(username.as_str())
                    .password(password.as_str())
                    .build()?;
                let response: auth::LoginResponse = self
                    .json_response_body_single_attempt(&endpoint, None)
                    .map_err(login_error)?;
                response.security.token
            }
            CentreonAuth::StaticToken { token } => token.clone(),
        };
        *self.token.write().unwrap_or_else(PoisonError::into_inner) = Some(token.clone());
        Ok(token)
    }

    /// explicitly log in and store the session token in the shared token cache
    ///
    /// for [CentreonAuth::Credentials] this calls the `POST login` endpoint
    /// and caches the returned session token, for [CentreonAuth::StaticToken]
    /// this just caches the configured token without any network traffic
    ///
    /// calling this explicitly is optional, all request methods lazily log
    /// in when the token cache is empty
    ///
    /// # Errors
    ///
    /// this can return an error if the web request fails or if the Centreon
    /// API rejects the configured credentials
    /// ([`crate::Error::LoginFailed`])
    pub fn login(&self) -> Result<(), crate::Error> {
        self.login_and_cache().map(|_| ())
    }

    /// explicitly log out, deleting the session token on the server
    ///
    /// the shared token cache is cleared even if the logout request fails,
    /// e.g. because the session token had already expired; unlike the other
    /// request methods this never lazily logs in or retries
    ///
    /// # Errors
    ///
    /// this can return an error if the web request fails or when the Centreon
    /// API returns an error response, e.g. when no valid session token was
    /// cached
    pub fn logout(&self) -> Result<(), crate::Error> {
        let token = self
            .token
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let result: Result<auth::LogoutResponse, crate::Error> =
            self.json_response_body_single_attempt(&auth::Logout, token.as_deref());
        result.map(|_| ())
    }
}

/// the runtime client object for a Centreon instance (async variant)
///
/// all request methods lazily log in when no session token is cached yet
/// and, since Centreon session tokens idle-expire after about an hour,
/// re-login and retry the request exactly once when it is rejected with a
/// 401 or 403 status
///
/// with a [CentreonAuth::StaticToken] no login happens at all and a 401 or
/// 403 response is surfaced as [`crate::Error::AuthTokenRejected`] without
/// any retry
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

    /// perform a single HTTP request, attaching the given session token (if
    /// any) as the `X-AUTH-TOKEN` header, without consulting the token cache
    /// and without any lazy login or retry logic
    async fn rest_single_attempt(
        &self,
        method: Method,
        endpoint: &str,
        parameters: &QueryParams<'_>,
        mime_type_and_body: Option<(&'static str, Vec<u8>)>,
        token: Option<&str>,
    ) -> Result<(reqwest::StatusCode, bytes::Bytes), crate::Error> {
        let mut url = self
            .api_url
            .join(endpoint)
            .map_err(crate::Error::CouldNotParseUrlFragment)?;
        parameters.add_to_url(&mut url);
        tracing::debug!(%url, %method, "Calling Centreon");
        let req = self.client.request(method.clone(), url.clone());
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

    /// the common choke point all REST API calls go through, shared logic
    /// between the methods below which differ in how they parse the response
    /// body and how often they call this
    ///
    /// this ensures a session token is available (lazily logging in if the
    /// cache is empty), attaches it as the `X-AUTH-TOKEN` header and, since
    /// Centreon deletes session tokens that have been idle for about an
    /// hour, invalidates the cached token when the response status is 401 or
    /// 403, logs in again and retries the request exactly once
    ///
    /// with a [CentreonAuth::StaticToken] there are no credentials to log in
    /// with, so a 401 or 403 response is surfaced as
    /// [`crate::Error::AuthTokenRejected`] without any retry instead
    async fn rest(
        &self,
        method: Method,
        endpoint: &str,
        parameters: QueryParams<'_>,
        mime_type_and_body: Option<(&'static str, Vec<u8>)>,
    ) -> Result<(reqwest::StatusCode, bytes::Bytes), crate::Error> {
        let token = self.ensure_token().await?;
        let first_attempt = self
            .rest_single_attempt(
                method.clone(),
                endpoint,
                &parameters,
                mime_type_and_body.clone(),
                Some(&token),
            )
            .await;
        match first_attempt {
            Err(crate::Error::ApiError { status, .. })
                if status == reqwest::StatusCode::UNAUTHORIZED
                    || status == reqwest::StatusCode::FORBIDDEN =>
            {
                if matches!(self.auth, CentreonAuth::StaticToken { .. }) {
                    tracing::error!(
                        "Centreon rejected the configured static token (status {status})"
                    );
                    return Err(crate::Error::AuthTokenRejected);
                }
                tracing::debug!(
                    "Centreon rejected the session token (status {status}), logging in again and retrying the request once"
                );
                {
                    let mut cache = self.token.write().unwrap_or_else(PoisonError::into_inner);
                    // only invalidate the token we used, another clone of
                    // this client might have refreshed the cache already
                    if cache.as_deref() == Some(token.as_str()) {
                        *cache = None;
                    }
                }
                let token = self
                    .ensure_token()
                    .await
                    .map_err(|e| crate::Error::ReloginFailedAfterTokenExpiry(Box::new(e)))?;
                self.rest_single_attempt(
                    method,
                    endpoint,
                    &parameters,
                    mime_type_and_body,
                    Some(&token),
                )
                .await
            }
            other => other,
        }
    }

    /// return the cached session token, lazily logging in first to populate
    /// the cache if it is empty
    ///
    /// # Errors
    ///
    /// this can return an error if the cache is empty and logging in fails
    async fn ensure_token(&self) -> Result<String, crate::Error> {
        let cached = self
            .token
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(token) = cached {
            Ok(token)
        } else {
            self.login_and_cache().await
        }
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

    /// use this to get a single page of the results of a paginating
    /// endpoint, requesting the given 1-based page number with the given
    /// page size limit
    ///
    /// # Errors
    ///
    /// this can return an error if the endpoint returns an error when creating
    /// the request body, when the web request fails, when the Centreon API
    /// returns an error response, when the pagination wrapper or one of its
    /// keys is missing or has an unexpected type or when the values can not
    /// be parsed as the result type
    #[expect(
        clippy::future_not_send,
        reason = "Endpoint implementations are not required to be Sync; callers that need a Send future can add their own bounds"
    )]
    pub async fn json_response_body_page<E, R>(
        &self,
        endpoint: &E,
        page: u64,
        limit: u64,
    ) -> Result<ResponsePage<R>, crate::Error>
    where
        E: Endpoint + ReturnsJsonResponse + Pageable,
        R: DeserializeOwned + std::fmt::Debug,
    {
        let method = endpoint.method();
        let path = endpoint.endpoint();
        let mut parameters = endpoint.parameters();
        parameters.push("page", page);
        parameters.push("limit", limit);
        let mime_type_and_body = endpoint.body()?;
        let (status, response_body) = self
            .rest(method, &path, parameters, mime_type_and_body)
            .await?;
        parse_pageable_response_body(status, &response_body)
    }

    /// use this to get the complete results of a paginating endpoint,
    /// requesting consecutive pages of `ALL_PAGES_LIMIT` (100) values each until
    /// the total reported by Centreon has been fetched
    ///
    /// # Errors
    ///
    /// this can return an error if the endpoint returns an error when creating
    /// the request body, when any of the web requests fails, when the Centreon
    /// API returns an error response, when the pagination wrapper or one of
    /// its keys is missing or has an unexpected type or when the values can
    /// not be parsed as the result type
    #[expect(
        clippy::future_not_send,
        reason = "Endpoint implementations are not required to be Sync; callers that need a Send future can add their own bounds"
    )]
    pub async fn json_response_body_all_pages<E, R>(
        &self,
        endpoint: &E,
    ) -> Result<Vec<R>, crate::Error>
    where
        E: Endpoint + ReturnsJsonResponse + Pageable,
        R: DeserializeOwned + std::fmt::Debug,
    {
        let method = endpoint.method();
        let path = endpoint.endpoint();
        let mut page: u64 = 1;
        let mut total_results = vec![];
        loop {
            let mut parameters = endpoint.parameters();
            parameters.push("page", page);
            parameters.push("limit", ALL_PAGES_LIMIT);
            let mime_type_and_body = endpoint.body()?;
            let (status, response_body) = self
                .rest(method.clone(), &path, parameters, mime_type_and_body)
                .await?;
            let response_page: ResponsePage<R> =
                parse_pageable_response_body(status, &response_body)?;
            total_results.extend(response_page.values);
            // deliberately use the requested page number and limit, not the
            // values echoed in the response meta, so a server echoing
            // unexpected values can not cause an endless loop
            if page.saturating_mul(ALL_PAGES_LIMIT) >= response_page.total {
                break;
            }
            page = page.saturating_add(1);
        }
        Ok(total_results)
    }

    /// use this to consume the complete results of a paginating endpoint
    /// lazily as an async [Stream](futures::stream::Stream), requesting
    /// consecutive pages of `ALL_PAGES_LIMIT` (100) values each on demand as
    /// the stream is polled
    ///
    /// the endpoint parameter accepts both `&E` (cloning the endpoint into
    /// the stream) and an [`Arc<E>`](std::sync::Arc) (shared with the stream)
    /// since the stream has to own the endpoint to be independent of the
    /// caller's lifetime
    ///
    /// errors are yielded as [Err] items; after an [Err] item the stream can
    /// be polled again to retry the failed page request
    pub fn json_response_body_all_pages_stream<E, R>(
        &self,
        endpoint: impl EndpointParameter<E>,
    ) -> AllPagesAsync<E, R>
    where
        E: Endpoint + ReturnsJsonResponse + Pageable + 'static,
        R: DeserializeOwned + std::fmt::Debug + 'static,
    {
        AllPagesAsync::new(self.clone(), endpoint.into_arc())
    }

    /// single-attempt variant of [Self::json_response_body] that attaches
    /// the given session token (if any) instead of consulting the token
    /// cache and never logs in or retries, used by [Self::login] and
    /// [Self::logout] which manage the token cache themselves
    #[expect(
        clippy::future_not_send,
        reason = "Endpoint implementations are not required to be Sync; callers that need a Send future can add their own bounds"
    )]
    async fn json_response_body_single_attempt<E, R>(
        &self,
        endpoint: &E,
        token: Option<&str>,
    ) -> Result<R, crate::Error>
    where
        E: Endpoint + ReturnsJsonResponse + NoPagination,
        R: DeserializeOwned + std::fmt::Debug,
    {
        let method = endpoint.method();
        let path = endpoint.endpoint();
        let parameters = endpoint.parameters();
        let mime_type_and_body = endpoint.body()?;
        let (status, response_body) = self
            .rest_single_attempt(method, &path, &parameters, mime_type_and_body, token)
            .await?;
        if response_body.is_empty() {
            Err(crate::Error::EmptyResponseBody(status))
        } else {
            parse_json_response_body(&response_body)
        }
    }

    /// log in with the configured authentication information, store the
    /// fresh session token in the shared token cache and return it
    ///
    /// # Errors
    ///
    /// this can return an error if the web request fails or if the Centreon
    /// API rejects the configured credentials
    /// ([`crate::Error::LoginFailed`])
    async fn login_and_cache(&self) -> Result<String, crate::Error> {
        let token = match &self.auth {
            CentreonAuth::Credentials { username, password } => {
                let endpoint = auth::Login::builder()
                    .login(username.as_str())
                    .password(password.as_str())
                    .build()?;
                let response: auth::LoginResponse = self
                    .json_response_body_single_attempt(&endpoint, None)
                    .await
                    .map_err(login_error)?;
                response.security.token
            }
            CentreonAuth::StaticToken { token } => token.clone(),
        };
        *self.token.write().unwrap_or_else(PoisonError::into_inner) = Some(token.clone());
        Ok(token)
    }

    /// explicitly log in and store the session token in the shared token cache
    ///
    /// for [CentreonAuth::Credentials] this calls the `POST login` endpoint
    /// and caches the returned session token, for [CentreonAuth::StaticToken]
    /// this just caches the configured token without any network traffic
    ///
    /// calling this explicitly is optional, all request methods lazily log
    /// in when the token cache is empty
    ///
    /// # Errors
    ///
    /// this can return an error if the web request fails or if the Centreon
    /// API rejects the configured credentials
    /// ([`crate::Error::LoginFailed`])
    pub async fn login(&self) -> Result<(), crate::Error> {
        self.login_and_cache().await.map(|_| ())
    }

    /// explicitly log out, deleting the session token on the server
    ///
    /// the shared token cache is cleared even if the logout request fails,
    /// e.g. because the session token had already expired; unlike the other
    /// request methods this never lazily logs in or retries
    ///
    /// # Errors
    ///
    /// this can return an error if the web request fails or when the Centreon
    /// API returns an error response, e.g. when no valid session token was
    /// cached
    pub async fn logout(&self) -> Result<(), crate::Error> {
        let token = self
            .token
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let result: Result<auth::LogoutResponse, crate::Error> = self
            .json_response_body_single_attempt(&auth::Logout, token.as_deref())
            .await;
        result.map(|_| ())
    }
}

/// an [Iterator] lazily yielding all values of a pageable endpoint,
/// fetching consecutive pages of `ALL_PAGES_LIMIT` (100) values on demand,
/// created by [Centreon::json_response_body_all_pages_iter]
#[derive(Debug)]
pub struct AllPages<'i, E, R> {
    /// the client used to fetch the pages
    client: &'i Centreon,
    /// the endpoint to request values from
    endpoint: &'i E,
    /// the 1-based page number to fetch next
    page: u64,
    /// the total number of values across all pages as reported by the last
    /// fetched page, [None] before the first page has been fetched
    total: Option<u64>,
    /// the number of values already yielded
    yielded: u64,
    /// true once the page satisfying the reported total has been fetched
    /// and no further requests should be made
    finished: bool,
    /// the values of the last fetched page that have not been consumed
    /// yet, in reverse order so [Vec::pop] yields them in the original order
    reversed_rest: Vec<R>,
}

impl<'i, E, R> AllPages<'i, E, R> {
    /// create a new [AllPages] iterator starting at the first page
    pub const fn new(client: &'i Centreon, endpoint: &'i E) -> Self {
        Self {
            client,
            endpoint,
            page: 1,
            total: None,
            yielded: 0,
            finished: false,
            reversed_rest: Vec::new(),
        }
    }
}

impl<E, R> Iterator for AllPages<'_, E, R>
where
    E: Endpoint + ReturnsJsonResponse + Pageable,
    R: DeserializeOwned + std::fmt::Debug,
{
    type Item = Result<R, crate::Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(next) = self.reversed_rest.pop() {
            self.yielded = self.yielded.saturating_add(1);
            return Some(Ok(next));
        }
        if self.finished {
            return None;
        }
        match self
            .client
            .json_response_body_page(self.endpoint, self.page, ALL_PAGES_LIMIT)
        {
            Err(e) => Some(Err(e)),
            Ok(response_page) => {
                self.total = Some(response_page.total);
                // deliberately use the requested page number and limit, not
                // the values echoed in the response meta, so a server echoing
                // unexpected values can not cause an endless loop
                if self.page.saturating_mul(ALL_PAGES_LIMIT) >= response_page.total {
                    self.finished = true;
                }
                self.page = self.page.saturating_add(1);
                self.reversed_rest = response_page.values;
                self.reversed_rest.reverse();
                if let Some(next) = self.reversed_rest.pop() {
                    self.yielded = self.yielded.saturating_add(1);
                    Some(Ok(next))
                } else {
                    // an empty page means there is nothing more to yield
                    // even if the reported total claims otherwise
                    self.finished = true;
                    None
                }
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        if let Some(total) = self.total {
            (
                self.reversed_rest.len(),
                usize::try_from(total.saturating_sub(self.yielded)).ok(),
            )
        } else {
            (0, None)
        }
    }
}

/// the boxed future type used by [AllPagesAsync] while it is fetching the
/// next page
type PageFuture<R> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<ResponsePage<R>, crate::Error>>>>;

/// an async [Stream](futures::stream::Stream) lazily yielding all values of
/// a pageable endpoint, fetching consecutive pages of `ALL_PAGES_LIMIT`
/// (100) values on demand, created by
/// [CentreonAsync::json_response_body_all_pages_stream]
pub struct AllPagesAsync<E, R> {
    /// the future currently fetching the next page, if any
    inner: Option<PageFuture<R>>,
    /// the client used to fetch the pages
    client: CentreonAsync,
    /// the endpoint to request values from
    endpoint: std::sync::Arc<E>,
    /// the 1-based page number to fetch next
    page: u64,
    /// the total number of values across all pages as reported by the last
    /// fetched page, [None] before the first page has been fetched
    total: Option<u64>,
    /// the number of values already yielded
    yielded: u64,
    /// true once the page satisfying the reported total has been fetched
    /// and no further requests should be made
    finished: bool,
    /// the values of the last fetched page that have not been consumed
    /// yet, in reverse order so [Vec::pop] yields them in the original order
    reversed_rest: Vec<R>,
}

// none of the fields are structurally pinned (the in-flight page future is
// behind its own Pin<Box<...>> which upholds its pinning guarantees), so the
// stream itself can safely be Unpin regardless of E and R
impl<E, R> Unpin for AllPagesAsync<E, R> {}

impl<E, R> std::fmt::Debug for AllPagesAsync<E, R>
where
    E: std::fmt::Debug,
    R: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AllPagesAsync")
            .field("client", &self.client)
            .field("endpoint", &self.endpoint)
            .field("page", &self.page)
            .field("total", &self.total)
            .field("yielded", &self.yielded)
            .field("finished", &self.finished)
            .field("reversed_rest", &self.reversed_rest)
            .finish_non_exhaustive()
    }
}

impl<E, R> AllPagesAsync<E, R> {
    /// create a new [AllPagesAsync] stream starting at the first page
    pub fn new(client: CentreonAsync, endpoint: std::sync::Arc<E>) -> Self {
        Self {
            inner: None,
            client,
            endpoint,
            page: 1,
            total: None,
            yielded: 0,
            finished: false,
            reversed_rest: Vec::new(),
        }
    }
}

impl<E, R> futures::stream::Stream for AllPagesAsync<E, R>
where
    E: Endpoint + ReturnsJsonResponse + Pageable + 'static,
    R: DeserializeOwned + std::fmt::Debug + 'static,
{
    type Item = Result<R, crate::Error>;

    fn poll_next(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        let this = self.get_mut();
        loop {
            if let Some(inner) = this.inner.as_mut() {
                match inner.as_mut().poll(cx) {
                    std::task::Poll::Pending => return std::task::Poll::Pending,
                    std::task::Poll::Ready(result) => {
                        this.inner = None;
                        match result {
                            Err(e) => return std::task::Poll::Ready(Some(Err(e))),
                            Ok(response_page) => {
                                this.total = Some(response_page.total);
                                // deliberately use the requested page number
                                // and limit, not the values echoed in the
                                // response meta, so a server echoing
                                // unexpected values can not cause an endless
                                // loop
                                if this.page.saturating_mul(ALL_PAGES_LIMIT) >= response_page.total
                                {
                                    this.finished = true;
                                }
                                this.page = this.page.saturating_add(1);
                                this.reversed_rest = response_page.values;
                                this.reversed_rest.reverse();
                                if this.reversed_rest.is_empty() {
                                    // an empty page means there is nothing
                                    // more to yield even if the reported
                                    // total claims otherwise
                                    this.finished = true;
                                }
                            }
                        }
                    }
                }
            }
            if let Some(next) = this.reversed_rest.pop() {
                this.yielded = this.yielded.saturating_add(1);
                return std::task::Poll::Ready(Some(Ok(next)));
            }
            if this.finished {
                return std::task::Poll::Ready(None);
            }
            let client = this.client.clone();
            let endpoint = std::sync::Arc::clone(&this.endpoint);
            let page = this.page;
            this.inner = Some(Box::pin(async move {
                client
                    .json_response_body_page(&*endpoint, page, ALL_PAGES_LIMIT)
                    .await
            }));
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        if let Some(total) = self.total {
            (
                self.reversed_rest.len(),
                usize::try_from(total.saturating_sub(self.yielded)).ok(),
            )
        } else {
            (0, None)
        }
    }
}

/// a trait to allow both `&E` and [`Arc<E>`](std::sync::Arc) as the endpoint
/// parameter of [CentreonAsync::json_response_body_all_pages_stream]
///
/// [Into] can not be used for this because it would treat the `&E` as the
/// value `E` itself and conflict with the other trait bounds
pub trait EndpointParameter<E> {
    /// convert the endpoint parameter into an [`Arc<E>`](std::sync::Arc)
    fn into_arc(self) -> std::sync::Arc<E>;
}

impl<E> EndpointParameter<E> for &E
where
    E: Clone,
{
    fn into_arc(self) -> std::sync::Arc<E> {
        std::sync::Arc::new(self.clone())
    }
}

impl<E> EndpointParameter<E> for std::sync::Arc<E> {
    fn into_arc(self) -> Self {
        self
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

    impl super::ReturnsJsonResponse for DummyEndpoint {}
    impl super::NoPagination for DummyEndpoint {}

    /// a dummy pageable endpoint to test the paginating client methods
    #[derive(Debug, Clone)]
    struct PageableDummyEndpoint;

    impl Endpoint for PageableDummyEndpoint {
        fn method(&self) -> Method {
            Method::GET
        }

        fn endpoint(&self) -> Cow<'static, str> {
            "monitoring/hosts".into()
        }
    }

    impl super::ReturnsJsonResponse for PageableDummyEndpoint {}
    impl super::Pageable for PageableDummyEndpoint {}

    /// how long the canned test HTTP server keeps waiting for the next
    /// request before it gives up
    const TEST_SERVER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

    /// a request recorded by the canned test HTTP server
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct RecordedRequest {
        /// the HTTP request line, e.g. `GET /api/latest/logout HTTP/1.1`
        request_line: String,
        /// the value of the `X-AUTH-TOKEN` header if it was present
        auth_token: Option<String>,
    }

    /// a canned HTTP response served by the test HTTP server
    struct CannedResponse {
        /// the HTTP status line without the version, e.g. `200 OK`
        status: &'static str,
        /// the JSON response body
        body: String,
    }

    /// a canned successful login response with the given session token
    fn login_response(token: &str) -> CannedResponse {
        CannedResponse {
            status: "200 OK",
            body: format!(
                r#"{{"contact": {{"id": 3, "name": "Admin", "alias": "admin", "email": null, "is_admin": true}}, "security": {{"token": "{token}"}}}}"#
            ),
        }
    }

    /// a canned authentication error response with the given status line and
    /// Centreon error code
    fn auth_error_response(status: &'static str, code: i64) -> CannedResponse {
        CannedResponse {
            status,
            body: format!(r#"{{"code": {code}, "message": "Session expired"}}"#),
        }
    }

    /// read one HTTP request from the stream and answer it with the canned
    /// response, returning the recorded request line and auth token header
    fn serve_connection(
        stream: std::net::TcpStream,
        response: &CannedResponse,
    ) -> Result<RecordedRequest, Box<dyn Error + Send + Sync>> {
        use std::io::{BufRead as _, Read as _, Write as _};
        let mut reader = std::io::BufReader::new(stream);
        let mut request_line = String::new();
        reader.read_line(&mut request_line)?;
        let request_line = request_line.trim_end().to_string();
        if request_line.is_empty() {
            return Err("connection closed before a request line was sent".into());
        }
        let mut auth_token = None;
        let mut content_length = 0usize;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line)?;
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                let value = value.trim();
                if name.eq_ignore_ascii_case("x-auth-token") {
                    auth_token = Some(value.to_string());
                } else if name.eq_ignore_ascii_case("content-length") {
                    content_length = value.parse()?;
                }
            }
        }
        let mut request_body = vec![0u8; content_length];
        reader.read_exact(&mut request_body)?;
        let response_text = format!(
            "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            response.status,
            response.body.len(),
            response.body,
        );
        reader.get_mut().write_all(response_text.as_bytes())?;
        Ok(RecordedRequest {
            request_line,
            auth_token,
        })
    }

    /// the join handle of a canned test HTTP server thread, yielding the
    /// requests it recorded
    type TestServerHandle = std::thread::JoinHandle<Vec<RecordedRequest>>;

    /// spawn a canned HTTP server on a random localhost port that answers
    /// one request per canned response (closing each connection afterwards)
    /// and returns the base URL and a handle yielding the recorded requests
    fn spawn_test_server(
        responses: Vec<CannedResponse>,
    ) -> Result<(String, TestServerHandle), Box<dyn Error>> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let url = format!("http://{}", listener.local_addr()?);
        let handle = std::thread::spawn(move || {
            let mut recorded = Vec::new();
            let start = std::time::Instant::now();
            let mut responses = responses.iter();
            let mut next_response = responses.next();
            while let Some(response) = next_response {
                match listener.accept() {
                    Ok((stream, _)) => {
                        if stream.set_nonblocking(false).is_err() {
                            break;
                        }
                        match serve_connection(stream, response) {
                            Ok(request) => recorded.push(request),
                            Err(_) => break,
                        }
                        next_response = responses.next();
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        if start.elapsed() > TEST_SERVER_TIMEOUT {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
            recorded
        });
        Ok((url, handle))
    }

    /// collect the requests recorded by the test server thread
    fn join_test_server(handle: TestServerHandle) -> Result<Vec<RecordedRequest>, Box<dyn Error>> {
        match handle.join() {
            Ok(recorded) => Ok(recorded),
            Err(_) => Err("test server thread panicked".into()),
        }
    }

    /// a config for a Centreon instance pointing at the given test server
    /// URL using username/password credentials
    fn test_server_config(url: &str) -> crate::config::CentreonInstance {
        crate::config::CentreonInstance {
            url: url.to_string(),
            api_version: None,
            ca_certificate: None,
            auth: crate::config::CentreonAuth::Credentials {
                username: "admin".to_string(),
                password: "centreon".to_string(),
            },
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
    fn test_ensure_token_lazily_caches_static_token() -> Result<(), Box<dyn Error>> {
        let config = test_instance_config();
        let client = super::Centreon::from_instance_config(&config)?;
        assert_eq!(
            client.ensure_token()?,
            "some-token",
            "ensure_token should return the configured static token"
        );
        let cached = client
            .token
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        assert_eq!(
            cached,
            Some("some-token".to_string()),
            "ensure_token should populate the token cache"
        );
        Ok(())
    }

    #[test]
    fn test_lazy_login_and_relogin_retry_once() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![
            login_response("token-1"),
            auth_error_response("401 Unauthorized", 401),
            login_response("token-2"),
            CannedResponse {
                status: "200 OK",
                body: r#"{"result": []}"#.to_string(),
            },
        ])?;
        let config = test_server_config(&url);
        let client = super::Centreon::from_instance_config(&config)?;
        let parsed: serde_json::Value = client.json_response_body(&DummyEndpoint)?;
        assert_eq!(parsed, serde_json::json!({"result": []}));
        assert_eq!(
            join_test_server(server)?,
            vec![
                RecordedRequest {
                    request_line: "POST /api/latest/login HTTP/1.1".to_string(),
                    auth_token: None,
                },
                RecordedRequest {
                    request_line: "GET /api/latest/monitoring/hosts HTTP/1.1".to_string(),
                    auth_token: Some("token-1".to_string()),
                },
                RecordedRequest {
                    request_line: "POST /api/latest/login HTTP/1.1".to_string(),
                    auth_token: None,
                },
                RecordedRequest {
                    request_line: "GET /api/latest/monitoring/hosts HTTP/1.1".to_string(),
                    auth_token: Some("token-2".to_string()),
                },
            ],
            "expected lazy login, a first attempt with the stale token, a re-login and one retry with the fresh token"
        );
        Ok(())
    }

    #[test]
    fn test_second_auth_failure_after_relogin_is_not_retried_again() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![
            login_response("token-1"),
            auth_error_response("403 Forbidden", 403),
            login_response("token-2"),
            auth_error_response("403 Forbidden", 403),
        ])?;
        let config = test_server_config(&url);
        let client = super::Centreon::from_instance_config(&config)?;
        let result: Result<serde_json::Value, _> = client.json_response_body(&DummyEndpoint);
        match result {
            Err(crate::Error::ApiError { status, .. }) => {
                assert_eq!(status, reqwest::StatusCode::FORBIDDEN);
            }
            other => return Err(format!("expected ApiError, got {other:?}").into()),
        }
        assert_eq!(
            join_test_server(server)?.len(),
            4,
            "the request should be retried exactly once after a re-login"
        );
        Ok(())
    }

    #[test]
    fn test_relogin_failure_is_wrapped() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![
            login_response("token-1"),
            auth_error_response("401 Unauthorized", 401),
            auth_error_response("401 Unauthorized", 401),
        ])?;
        let config = test_server_config(&url);
        let client = super::Centreon::from_instance_config(&config)?;
        let result: Result<serde_json::Value, _> = client.json_response_body(&DummyEndpoint);
        match result {
            Err(crate::Error::ReloginFailedAfterTokenExpiry(inner)) => match *inner {
                crate::Error::LoginFailed { status, .. } => {
                    assert_eq!(status, reqwest::StatusCode::UNAUTHORIZED);
                }
                other => return Err(format!("expected LoginFailed, got {other:?}").into()),
            },
            other => {
                return Err(
                    format!("expected ReloginFailedAfterTokenExpiry, got {other:?}").into(),
                );
            }
        }
        assert_eq!(
            join_test_server(server)?.len(),
            3,
            "no request retry should happen when the re-login itself fails"
        );
        Ok(())
    }

    /// a config for a Centreon instance pointing at the given test server
    /// URL using a static long-lived token
    fn test_server_static_token_config(url: &str) -> crate::config::CentreonInstance {
        crate::config::CentreonInstance {
            url: url.to_string(),
            api_version: None,
            ca_certificate: None,
            auth: crate::config::CentreonAuth::StaticToken {
                token: "static-token".to_string(),
            },
        }
    }

    #[test]
    fn test_static_token_401_is_auth_token_rejected_without_retry() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![auth_error_response("401 Unauthorized", 401)])?;
        let config = test_server_static_token_config(&url);
        let client = super::Centreon::from_instance_config(&config)?;
        let result: Result<serde_json::Value, _> = client.json_response_body(&DummyEndpoint);
        match result {
            Err(crate::Error::AuthTokenRejected) => {}
            other => return Err(format!("expected AuthTokenRejected, got {other:?}").into()),
        }
        assert_eq!(
            join_test_server(server)?,
            vec![RecordedRequest {
                request_line: "GET /api/latest/monitoring/hosts HTTP/1.1".to_string(),
                auth_token: Some("static-token".to_string()),
            }],
            "a static token should be used without any login and a 401 should not be retried"
        );
        Ok(())
    }

    #[test]
    fn test_static_token_403_is_auth_token_rejected_without_retry() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![auth_error_response("403 Forbidden", 403)])?;
        let config = test_server_static_token_config(&url);
        let client = super::Centreon::from_instance_config(&config)?;
        let result: Result<serde_json::Value, _> = client.json_response_body(&DummyEndpoint);
        match result {
            Err(crate::Error::AuthTokenRejected) => {}
            other => return Err(format!("expected AuthTokenRejected, got {other:?}").into()),
        }
        assert_eq!(
            join_test_server(server)?.len(),
            1,
            "a 403 with a static token should not be retried"
        );
        Ok(())
    }

    #[test]
    fn test_static_token_request_without_login() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![CannedResponse {
            status: "200 OK",
            body: r#"{"result": []}"#.to_string(),
        }])?;
        let config = test_server_static_token_config(&url);
        let client = super::Centreon::from_instance_config(&config)?;
        let parsed: serde_json::Value = client.json_response_body(&DummyEndpoint)?;
        assert_eq!(parsed, serde_json::json!({"result": []}));
        assert_eq!(
            join_test_server(server)?,
            vec![RecordedRequest {
                request_line: "GET /api/latest/monitoring/hosts HTTP/1.1".to_string(),
                auth_token: Some("static-token".to_string()),
            }],
            "a static token should be sent directly without any login request"
        );
        Ok(())
    }

    #[test]
    fn test_async_static_token_401_is_auth_token_rejected_without_retry()
    -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![auth_error_response("401 Unauthorized", 401)])?;
        let config = test_server_static_token_config(&url);
        let client = super::CentreonAsync::from_instance_config(&config)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let result: Result<serde_json::Value, _> =
            runtime.block_on(client.json_response_body(&DummyEndpoint));
        match result {
            Err(crate::Error::AuthTokenRejected) => {}
            other => return Err(format!("expected AuthTokenRejected, got {other:?}").into()),
        }
        assert_eq!(
            join_test_server(server)?,
            vec![RecordedRequest {
                request_line: "GET /api/latest/monitoring/hosts HTTP/1.1".to_string(),
                auth_token: Some("static-token".to_string()),
            }],
            "a static token should be used without any login and a 401 should not be retried"
        );
        Ok(())
    }

    #[test]
    fn test_platform_versions_end_to_end() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![CannedResponse {
            status: "200 OK",
            body: r#"{"web": {"version": "22.04.0", "major": "22", "minor": "04", "fix": "0"}, "modules": {}, "widgets": {}}"#.to_string(),
        }])?;
        let config = test_server_static_token_config(&url);
        let client = super::Centreon::from_instance_config(&config)?;
        let versions: crate::api::platform::VersionsResponse =
            client.json_response_body(&crate::api::platform::Versions)?;
        assert_eq!(versions.web.version, "22.04.0");
        assert_eq!(versions.web.major, "22");
        assert_eq!(versions.web.minor, "04");
        assert_eq!(versions.web.fix, "0");
        assert!(versions.modules.is_empty(), "expected no modules");
        assert!(versions.widgets.is_empty(), "expected no widgets");
        assert_eq!(
            join_test_server(server)?,
            vec![RecordedRequest {
                request_line: "GET /api/latest/platform/versions HTTP/1.1".to_string(),
                auth_token: Some("static-token".to_string()),
            }],
            "the versions request should hit the platform/versions path with the auth token attached"
        );
        Ok(())
    }

    #[test]
    fn test_logout_uses_cached_token_and_clears_cache() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![CannedResponse {
            status: "200 OK",
            body: r#"{"message": "Successful logout"}"#.to_string(),
        }])?;
        let mut config = test_server_config(&url);
        config.auth = crate::config::CentreonAuth::StaticToken {
            token: "static-token".to_string(),
        };
        let client = super::Centreon::from_instance_config(&config)?;
        client.login()?;
        client.logout()?;
        let cached = client
            .token
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        assert_eq!(cached, None, "logout should clear the token cache");
        assert_eq!(
            join_test_server(server)?,
            vec![RecordedRequest {
                request_line: "GET /api/latest/logout HTTP/1.1".to_string(),
                auth_token: Some("static-token".to_string()),
            }],
            "logout should be the only request and carry the cached token"
        );
        Ok(())
    }

    #[test]
    fn test_async_lazy_login_and_relogin_retry_once() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![
            login_response("token-1"),
            auth_error_response("401 Unauthorized", 401),
            login_response("token-2"),
            CannedResponse {
                status: "200 OK",
                body: r#"{"result": []}"#.to_string(),
            },
        ])?;
        let config = test_server_config(&url);
        let client = super::CentreonAsync::from_instance_config(&config)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let parsed: serde_json::Value =
            runtime.block_on(client.json_response_body(&DummyEndpoint))?;
        assert_eq!(parsed, serde_json::json!({"result": []}));
        assert_eq!(
            join_test_server(server)?,
            vec![
                RecordedRequest {
                    request_line: "POST /api/latest/login HTTP/1.1".to_string(),
                    auth_token: None,
                },
                RecordedRequest {
                    request_line: "GET /api/latest/monitoring/hosts HTTP/1.1".to_string(),
                    auth_token: Some("token-1".to_string()),
                },
                RecordedRequest {
                    request_line: "POST /api/latest/login HTTP/1.1".to_string(),
                    auth_token: None,
                },
                RecordedRequest {
                    request_line: "GET /api/latest/monitoring/hosts HTTP/1.1".to_string(),
                    auth_token: Some("token-2".to_string()),
                },
            ],
            "expected lazy login, a first attempt with the stale token, a re-login and one retry with the fresh token"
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

    #[test]
    fn test_parse_pageable_response_body() -> Result<(), Box<dyn Error>> {
        let body = br#"{"result": [1, 2, 3], "meta": {"page": 2, "limit": 10, "search": {}, "sort_by": {}, "total": 23}}"#;
        let page: super::ResponsePage<u64> =
            super::parse_pageable_response_body(reqwest::StatusCode::OK, body)?;
        assert_eq!(page.values, vec![1, 2, 3]);
        assert_eq!(page.page, 2);
        assert_eq!(page.limit, 10);
        assert_eq!(page.total, 23);
        Ok(())
    }

    #[test]
    fn test_parse_pageable_response_body_empty_body() -> Result<(), Box<dyn Error>> {
        let result: Result<super::ResponsePage<u64>, _> =
            super::parse_pageable_response_body(reqwest::StatusCode::OK, b"");
        match result {
            Err(crate::Error::EmptyResponseBody(status)) => {
                assert_eq!(status, reqwest::StatusCode::OK);
            }
            other => return Err(format!("expected EmptyResponseBody, got {other:?}").into()),
        }
        Ok(())
    }

    #[test]
    fn test_parse_pageable_response_body_non_object() -> Result<(), Box<dyn Error>> {
        let result: Result<super::ResponsePage<u64>, _> =
            super::parse_pageable_response_body(reqwest::StatusCode::OK, b"[1, 2, 3]");
        match result {
            Err(crate::Error::NonObjectResponseBody(status)) => {
                assert_eq!(status, reqwest::StatusCode::OK);
            }
            other => return Err(format!("expected NonObjectResponseBody, got {other:?}").into()),
        }
        Ok(())
    }

    #[test]
    fn test_parse_pageable_response_body_missing_keys() -> Result<(), Box<dyn Error>> {
        for (body, expected_key) in [
            (br#"{"result": [1, 2, 3]}"#.as_slice(), "meta"),
            (
                br#"{"result": [], "meta": {"limit": 10, "total": 0}}"#.as_slice(),
                "page",
            ),
            (
                br#"{"result": [], "meta": {"page": 1, "total": 0}}"#.as_slice(),
                "limit",
            ),
            (
                br#"{"result": [], "meta": {"page": 1, "limit": 10}}"#.as_slice(),
                "total",
            ),
            (
                br#"{"meta": {"page": 1, "limit": 10, "total": 0}}"#.as_slice(),
                "result",
            ),
        ] {
            let result: Result<super::ResponsePage<u64>, _> =
                super::parse_pageable_response_body(reqwest::StatusCode::OK, body);
            match result {
                Err(crate::Error::PaginationKeyMissing(key)) => {
                    assert_eq!(key, expected_key);
                }
                other => {
                    return Err(format!(
                        "expected PaginationKeyMissing({expected_key}), got {other:?}"
                    )
                    .into());
                }
            }
        }
        Ok(())
    }

    #[test]
    fn test_parse_pageable_response_body_wrong_key_types() -> Result<(), Box<dyn Error>> {
        for (body, expected_key) in [
            (br#"{"result": [], "meta": [1, 2, 3]}"#.as_slice(), "meta"),
            (
                br#"{"result": [], "meta": {"page": "1", "limit": 10, "total": 0}}"#.as_slice(),
                "page",
            ),
            (
                br#"{"result": [], "meta": {"page": 1, "limit": 10, "total": -1}}"#.as_slice(),
                "total",
            ),
        ] {
            let result: Result<super::ResponsePage<u64>, _> =
                super::parse_pageable_response_body(reqwest::StatusCode::OK, body);
            match result {
                Err(crate::Error::PaginationKeyHasWrongType(key)) => {
                    assert_eq!(key, expected_key);
                }
                other => {
                    return Err(format!(
                        "expected PaginationKeyHasWrongType({expected_key}), got {other:?}"
                    )
                    .into());
                }
            }
        }
        Ok(())
    }

    #[test]
    fn test_json_response_body_page() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![CannedResponse {
            status: "200 OK",
            body: r#"{"result": [1, 2], "meta": {"page": 2, "limit": 2, "search": {}, "sort_by": {}, "total": 5}}"#.to_string(),
        }])?;
        let config = test_server_static_token_config(&url);
        let client = super::Centreon::from_instance_config(&config)?;
        let page: super::ResponsePage<u64> =
            client.json_response_body_page(&PageableDummyEndpoint, 2, 2)?;
        assert_eq!(page.values, vec![1, 2]);
        assert_eq!(page.page, 2);
        assert_eq!(page.limit, 2);
        assert_eq!(page.total, 5);
        assert_eq!(
            join_test_server(server)?,
            vec![RecordedRequest {
                request_line: "GET /api/latest/monitoring/hosts?page=2&limit=2 HTTP/1.1"
                    .to_string(),
                auth_token: Some("static-token".to_string()),
            }],
            "the page request should carry the 1-based page and limit query parameters"
        );
        Ok(())
    }

    #[test]
    fn test_json_response_body_all_pages() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![
            CannedResponse {
                status: "200 OK",
                body: r#"{"result": [1, 2], "meta": {"page": 1, "limit": 100, "search": {}, "sort_by": {}, "total": 205}}"#.to_string(),
            },
            CannedResponse {
                status: "200 OK",
                body: r#"{"result": [3, 4], "meta": {"page": 2, "limit": 100, "search": {}, "sort_by": {}, "total": 205}}"#.to_string(),
            },
            CannedResponse {
                status: "200 OK",
                body: r#"{"result": [5], "meta": {"page": 3, "limit": 100, "search": {}, "sort_by": {}, "total": 205}}"#.to_string(),
            },
        ])?;
        let config = test_server_static_token_config(&url);
        let client = super::Centreon::from_instance_config(&config)?;
        let values: Vec<u64> = client.json_response_body_all_pages(&PageableDummyEndpoint)?;
        assert_eq!(values, vec![1, 2, 3, 4, 5]);
        assert_eq!(
            join_test_server(server)?
                .iter()
                .map(|r| r.request_line.clone())
                .collect::<Vec<_>>(),
            vec![
                "GET /api/latest/monitoring/hosts?page=1&limit=100 HTTP/1.1".to_string(),
                "GET /api/latest/monitoring/hosts?page=2&limit=100 HTTP/1.1".to_string(),
                "GET /api/latest/monitoring/hosts?page=3&limit=100 HTTP/1.1".to_string(),
            ],
            "all pages should be requested with consecutive 1-based page numbers until the total is reached"
        );
        Ok(())
    }

    #[test]
    fn test_json_response_body_all_pages_single_page() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![CannedResponse {
            status: "200 OK",
            body: r#"{"result": [1, 2, 3], "meta": {"page": 1, "limit": 100, "search": {}, "sort_by": {}, "total": 3}}"#.to_string(),
        }])?;
        let config = test_server_static_token_config(&url);
        let client = super::Centreon::from_instance_config(&config)?;
        let values: Vec<u64> = client.json_response_body_all_pages(&PageableDummyEndpoint)?;
        assert_eq!(values, vec![1, 2, 3]);
        assert_eq!(
            join_test_server(server)?.len(),
            1,
            "a total smaller than the page size should be fetched with a single request"
        );
        Ok(())
    }

    #[test]
    fn test_json_response_body_all_pages_iter() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![
            CannedResponse {
                status: "200 OK",
                body: r#"{"result": [1, 2], "meta": {"page": 1, "limit": 100, "search": {}, "sort_by": {}, "total": 205}}"#.to_string(),
            },
            CannedResponse {
                status: "200 OK",
                body: r#"{"result": [3, 4], "meta": {"page": 2, "limit": 100, "search": {}, "sort_by": {}, "total": 205}}"#.to_string(),
            },
            CannedResponse {
                status: "200 OK",
                body: r#"{"result": [5], "meta": {"page": 3, "limit": 100, "search": {}, "sort_by": {}, "total": 205}}"#.to_string(),
            },
        ])?;
        let config = test_server_static_token_config(&url);
        let client = super::Centreon::from_instance_config(&config)?;
        let endpoint = PageableDummyEndpoint;
        let mut iter = client.json_response_body_all_pages_iter::<_, u64>(&endpoint);
        assert_eq!(
            iter.size_hint(),
            (0, None),
            "before the first fetch neither bound of the size hint is known"
        );
        match iter.next() {
            Some(Ok(first)) => assert_eq!(first, 1, "the first value should be yielded first"),
            other => return Err(format!("expected Some(Ok(1)), got {other:?}").into()),
        }
        assert_eq!(
            iter.size_hint(),
            (1, Some(204)),
            "after the first fetch the lower bound should be the buffered values and the upper bound the best-effort remainder of the reported total"
        );
        let values = iter.collect::<Result<Vec<u64>, _>>()?;
        assert_eq!(values, vec![2, 3, 4, 5]);
        assert_eq!(
            join_test_server(server)?
                .iter()
                .map(|r| r.request_line.clone())
                .collect::<Vec<_>>(),
            vec![
                "GET /api/latest/monitoring/hosts?page=1&limit=100 HTTP/1.1".to_string(),
                "GET /api/latest/monitoring/hosts?page=2&limit=100 HTTP/1.1".to_string(),
                "GET /api/latest/monitoring/hosts?page=3&limit=100 HTTP/1.1".to_string(),
            ],
            "the iterator should request consecutive 1-based pages lazily until the total is reached"
        );
        Ok(())
    }

    #[test]
    fn test_all_pages_iter_stops_after_empty_page() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![CannedResponse {
            status: "200 OK",
            body: r#"{"result": [], "meta": {"page": 1, "limit": 100, "search": {}, "sort_by": {}, "total": 205}}"#.to_string(),
        }])?;
        let config = test_server_static_token_config(&url);
        let client = super::Centreon::from_instance_config(&config)?;
        let endpoint = PageableDummyEndpoint;
        let values = client
            .json_response_body_all_pages_iter::<_, u64>(&endpoint)
            .collect::<Result<Vec<u64>, _>>()?;
        assert_eq!(values, Vec::<u64>::new());
        assert_eq!(
            join_test_server(server)?.len(),
            1,
            "an empty page should end the iteration even if the reported total claims more values"
        );
        Ok(())
    }

    #[test]
    fn test_all_pages_iter_yields_error_items() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![CannedResponse {
            status: "500 Internal Server Error",
            body: r#"{"code": 500, "message": "Internal server error"}"#.to_string(),
        }])?;
        let config = test_server_static_token_config(&url);
        let client = super::Centreon::from_instance_config(&config)?;
        let endpoint = PageableDummyEndpoint;
        let mut iter = client.json_response_body_all_pages_iter::<_, u64>(&endpoint);
        match iter.next() {
            Some(Err(crate::Error::ApiError { status, .. })) => {
                assert_eq!(status, reqwest::StatusCode::INTERNAL_SERVER_ERROR);
            }
            other => return Err(format!("expected Some(Err(ApiError)), got {other:?}").into()),
        }
        assert_eq!(
            join_test_server(server)?.len(),
            1,
            "the error should come from a single failed page request"
        );
        Ok(())
    }

    #[test]
    fn test_async_json_response_body_all_pages_stream() -> Result<(), Box<dyn Error>> {
        use futures::stream::StreamExt as _;
        let (url, server) = spawn_test_server(vec![
            CannedResponse {
                status: "200 OK",
                body: r#"{"result": [1, 2], "meta": {"page": 1, "limit": 100, "search": {}, "sort_by": {}, "total": 205}}"#.to_string(),
            },
            CannedResponse {
                status: "200 OK",
                body: r#"{"result": [3, 4], "meta": {"page": 2, "limit": 100, "search": {}, "sort_by": {}, "total": 205}}"#.to_string(),
            },
            CannedResponse {
                status: "200 OK",
                body: r#"{"result": [5], "meta": {"page": 3, "limit": 100, "search": {}, "sort_by": {}, "total": 205}}"#.to_string(),
            },
        ])?;
        let config = test_server_static_token_config(&url);
        let client = super::CentreonAsync::from_instance_config(&config)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let stream = client.json_response_body_all_pages_stream::<_, u64>(&PageableDummyEndpoint);
        let values = runtime.block_on(stream.collect::<Vec<_>>());
        let values = values.into_iter().collect::<Result<Vec<u64>, _>>()?;
        assert_eq!(values, vec![1, 2, 3, 4, 5]);
        assert_eq!(
            join_test_server(server)?
                .iter()
                .map(|r| r.request_line.clone())
                .collect::<Vec<_>>(),
            vec![
                "GET /api/latest/monitoring/hosts?page=1&limit=100 HTTP/1.1".to_string(),
                "GET /api/latest/monitoring/hosts?page=2&limit=100 HTTP/1.1".to_string(),
                "GET /api/latest/monitoring/hosts?page=3&limit=100 HTTP/1.1".to_string(),
            ],
            "the stream should request consecutive 1-based pages lazily until the total is reached"
        );
        Ok(())
    }

    #[test]
    fn test_async_all_pages_stream_accepts_arc_endpoint() -> Result<(), Box<dyn Error>> {
        use futures::stream::StreamExt as _;
        let (url, server) = spawn_test_server(vec![CannedResponse {
            status: "200 OK",
            body: r#"{"result": [1, 2, 3], "meta": {"page": 1, "limit": 100, "search": {}, "sort_by": {}, "total": 3}}"#.to_string(),
        }])?;
        let config = test_server_static_token_config(&url);
        let client = super::CentreonAsync::from_instance_config(&config)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let endpoint = std::sync::Arc::new(PageableDummyEndpoint);
        let stream = client.json_response_body_all_pages_stream::<_, u64>(endpoint);
        let values = runtime.block_on(stream.collect::<Vec<_>>());
        let values = values.into_iter().collect::<Result<Vec<u64>, _>>()?;
        assert_eq!(values, vec![1, 2, 3]);
        assert_eq!(
            join_test_server(server)?.len(),
            1,
            "a total smaller than the page size should be fetched with a single request"
        );
        Ok(())
    }

    #[test]
    fn test_async_all_pages_stream_yields_error_items() -> Result<(), Box<dyn Error>> {
        use futures::stream::StreamExt as _;
        let (url, server) = spawn_test_server(vec![CannedResponse {
            status: "500 Internal Server Error",
            body: r#"{"code": 500, "message": "Internal server error"}"#.to_string(),
        }])?;
        let config = test_server_static_token_config(&url);
        let client = super::CentreonAsync::from_instance_config(&config)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let mut stream =
            client.json_response_body_all_pages_stream::<_, u64>(&PageableDummyEndpoint);
        match runtime.block_on(stream.next()) {
            Some(Err(crate::Error::ApiError { status, .. })) => {
                assert_eq!(status, reqwest::StatusCode::INTERNAL_SERVER_ERROR);
            }
            other => return Err(format!("expected Some(Err(ApiError)), got {other:?}").into()),
        }
        assert_eq!(
            join_test_server(server)?.len(),
            1,
            "the error should come from a single failed page request"
        );
        Ok(())
    }

    #[test]
    fn test_async_json_response_body_page_and_all_pages() -> Result<(), Box<dyn Error>> {
        let (url, server) = spawn_test_server(vec![
            CannedResponse {
                status: "200 OK",
                body: r#"{"result": [1], "meta": {"page": 1, "limit": 1, "search": {}, "sort_by": {}, "total": 2}}"#.to_string(),
            },
            CannedResponse {
                status: "200 OK",
                body: r#"{"result": [1, 2], "meta": {"page": 1, "limit": 100, "search": {}, "sort_by": {}, "total": 2}}"#.to_string(),
            },
        ])?;
        let config = test_server_static_token_config(&url);
        let client = super::CentreonAsync::from_instance_config(&config)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let page: super::ResponsePage<u64> =
            runtime.block_on(client.json_response_body_page(&PageableDummyEndpoint, 1, 1))?;
        assert_eq!(page.values, vec![1]);
        assert_eq!(page.page, 1);
        assert_eq!(page.limit, 1);
        assert_eq!(page.total, 2);
        let values: Vec<u64> =
            runtime.block_on(client.json_response_body_all_pages(&PageableDummyEndpoint))?;
        assert_eq!(values, vec![1, 2]);
        assert_eq!(
            join_test_server(server)?
                .iter()
                .map(|r| r.request_line.clone())
                .collect::<Vec<_>>(),
            vec![
                "GET /api/latest/monitoring/hosts?page=1&limit=1 HTTP/1.1".to_string(),
                "GET /api/latest/monitoring/hosts?page=1&limit=100 HTTP/1.1".to_string(),
            ],
            "the async paginating methods should send the same requests as the blocking ones"
        );
        Ok(())
    }
}
