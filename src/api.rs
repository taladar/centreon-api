//! Endpoint abstraction and query parameter machinery for the Centreon REST
//! API: the [Endpoint] trait implemented by every API endpoint type, the
//! marker traits [ReturnsJsonResponse], [NoPagination] and [Pageable] used to
//! select the correct client method at compile time, and the
//! [QueryParams]/[ParamValue] machinery used to build URL query parameters

use std::borrow::Cow;

use reqwest::Method;
use url::Url;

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
