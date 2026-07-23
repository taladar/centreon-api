//! Configuration endpoints of the Centreon REST API, currently
//! `GET configuration/hosts` which lists the configured hosts
//!
//! Unlike the monitoring endpoints these return the objects as they are
//! configured in Centreon, not their realtime monitoring status; use
//! [ListResources](crate::api::monitoring::ListResources) for the latter

use std::borrow::Cow;

use derive_builder::Builder;
use reqwest::Method;
use serde::Deserialize;

use crate::api::{Endpoint, Pageable, QueryParams, ReturnsJsonResponse};
use crate::search::{Search, SortBy};

/// a reference to another configuration object by id and name, used for the
/// monitoring server, templates, timeperiods, severity, categories and
/// groups of a [Host]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ObjectRef {
    /// the id of the referenced configuration object
    pub id: u64,
    /// the name of the referenced configuration object
    pub name: String,
}

/// The endpoint for `GET configuration/hosts`, listing the configured
/// hosts.
///
/// This is a [Pageable] endpoint, use it with
/// `json_response_body_page`, `json_response_body_all_pages`,
/// `json_response_body_all_pages_iter` (blocking) or
/// `json_response_body_all_pages_stream` (async) and [Host] as the result
/// type.
///
/// The fields available to [Search] expressions and [SortBy] are: `id`,
/// `name`, `address`, `poller.id`, `poller.name`, `category.id`,
/// `category.name`, `severity.id`, `severity.name`, `group.id`,
/// `group.name` and `is_activated`.
///
/// ```
/// use centreon_api::api::configuration::ListHosts;
/// use centreon_api::search::{Search, SortBy};
///
/// # fn main() -> Result<(), centreon_api::Error> {
/// let endpoint = ListHosts::builder()
///     .search(Search::like("name", "%web%"))
///     .sort_by(vec![SortBy::ascending("name")])
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Default, Builder)]
#[builder(build_fn(error = "crate::Error"))]
pub struct ListHosts {
    /// only return hosts matching this search expression
    #[builder(default, setter(strip_option))]
    search: Option<Search>,
    /// return the hosts sorted by these criteria, in slice order of
    /// priority
    #[builder(default)]
    sort_by: Vec<SortBy>,
}

impl ListHosts {
    /// Create a builder for the endpoint.
    #[must_use]
    pub fn builder() -> ListHostsBuilder {
        ListHostsBuilder::default()
    }
}

impl Endpoint for ListHosts {
    fn method(&self) -> Method {
        Method::GET
    }

    fn endpoint(&self) -> Cow<'static, str> {
        "configuration/hosts".into()
    }

    fn parameters(&self) -> QueryParams<'_> {
        let mut params = QueryParams::default();
        params.push_opt("search", self.search.as_ref());
        if !self.sort_by.is_empty() {
            params.push("sort_by", self.sort_by.as_slice());
        }
        params
    }
}

impl ReturnsJsonResponse for ListHosts {}
impl Pageable for ListHosts {}

/// a configured host as returned by [ListHosts], following the
/// `FindHostsResponse` schema of the Centreon OpenAPI spec
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Host {
    /// the id of the host
    pub id: u64,
    /// the name of the host
    pub name: String,
    /// the alias of the host
    #[serde(default)]
    pub alias: Option<String>,
    /// the IP address or domain name of the host
    pub address: String,
    /// the monitoring server (poller) monitoring the host
    pub monitoring_server: ObjectRef,
    /// the host templates associated with the host, in inheritance order
    #[serde(default)]
    pub templates: Vec<ObjectRef>,
    /// the number of time units (60 seconds with the default time unit)
    /// between regularly scheduled checks of the host
    #[serde(default)]
    pub normal_check_interval: Option<u64>,
    /// the number of time units (60 seconds with the default time unit) to
    /// wait before scheduling a re-check after a non-UP state was detected
    #[serde(default)]
    pub retry_check_interval: Option<u64>,
    /// the timeperiod during which notifications are sent for the host
    #[serde(default)]
    pub notification_timeperiod: Option<ObjectRef>,
    /// the timeperiod during which the host is checked
    #[serde(default)]
    pub check_timeperiod: Option<ObjectRef>,
    /// the severity assigned to the host
    #[serde(default)]
    pub severity: Option<ObjectRef>,
    /// the host categories the host belongs to
    #[serde(default)]
    pub categories: Vec<ObjectRef>,
    /// the host groups the host belongs to
    #[serde(default)]
    pub groups: Vec<ObjectRef>,
    /// whether the host is activated
    pub is_activated: bool,
}

#[cfg(test)]
mod test {
    use super::{Host, ListHosts, ObjectRef};
    use crate::api::Endpoint as _;
    use crate::search::{Search, SortBy};
    use pretty_assertions::assert_eq;
    use reqwest::Method;
    use std::error::Error;

    #[test]
    fn test_list_hosts_endpoint_defaults() -> Result<(), Box<dyn Error>> {
        let endpoint = ListHosts::builder().build()?;
        assert_eq!(endpoint.method(), Method::GET);
        assert_eq!(endpoint.endpoint(), "configuration/hosts");
        assert!(
            endpoint.body()?.is_none(),
            "list hosts should not have a request body"
        );
        let mut url = url::Url::parse("https://example.com/centreon/api/latest/")?;
        url = url.join(&endpoint.endpoint())?;
        endpoint.parameters().add_to_url(&mut url);
        assert_eq!(
            url.as_str(),
            "https://example.com/centreon/api/latest/configuration/hosts",
            "an unfiltered listing should not have any query parameters"
        );
        Ok(())
    }

    #[test]
    fn test_list_hosts_parameters() -> Result<(), Box<dyn Error>> {
        let endpoint = ListHosts::builder()
            .search(Search::like("name", "%web%"))
            .sort_by(vec![
                SortBy::ascending("poller.name"),
                SortBy::ascending("name"),
            ])
            .build()?;
        let mut url =
            url::Url::parse("https://example.com/centreon/api/latest/configuration/hosts")?;
        endpoint.parameters().add_to_url(&mut url);
        let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        assert_eq!(
            pairs,
            vec![
                (
                    "search".to_string(),
                    r#"{"name":{"$lk":"%web%"}}"#.to_string()
                ),
                (
                    "sort_by".to_string(),
                    r#"{"poller.name":"ASC","name":"ASC"}"#.to_string()
                ),
            ]
        );
        Ok(())
    }

    /// a host based on the field examples of the `FindHostsResponse`
    /// schema in the Centreon OpenAPI spec
    /// (`Configuration/Host/Schema/FindHostsResponse.yaml` in
    /// `centreon/doc/API/latest/onPremise`)
    #[test]
    fn test_parse_host() -> Result<(), Box<dyn Error>> {
        let parsed: Host = serde_json::from_str(
            r#"
            {
                "id": 1,
                "name": "Centreon-Server",
                "alias": "Monitoring Server",
                "address": "127.0.0.1",
                "monitoring_server": {
                    "id": 1,
                    "name": "Central"
                },
                "templates": [
                    {
                        "id": 2,
                        "name": "generic-host"
                    }
                ],
                "normal_check_interval": 5,
                "retry_check_interval": 1,
                "notification_timeperiod": {
                    "id": 1,
                    "name": "24x7"
                },
                "check_timeperiod": {
                    "id": 1,
                    "name": "24x7"
                },
                "severity": {
                    "id": 1,
                    "name": "Priority 1"
                },
                "categories": [
                    {
                        "id": 1,
                        "name": "host-category-name"
                    }
                ],
                "groups": [
                    {
                        "id": 1,
                        "name": "host-group-name"
                    }
                ],
                "is_activated": true
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            Host {
                id: 1,
                name: "Centreon-Server".to_string(),
                alias: Some("Monitoring Server".to_string()),
                address: "127.0.0.1".to_string(),
                monitoring_server: ObjectRef {
                    id: 1,
                    name: "Central".to_string(),
                },
                templates: vec![ObjectRef {
                    id: 2,
                    name: "generic-host".to_string(),
                }],
                normal_check_interval: Some(5),
                retry_check_interval: Some(1),
                notification_timeperiod: Some(ObjectRef {
                    id: 1,
                    name: "24x7".to_string(),
                }),
                check_timeperiod: Some(ObjectRef {
                    id: 1,
                    name: "24x7".to_string(),
                }),
                severity: Some(ObjectRef {
                    id: 1,
                    name: "Priority 1".to_string(),
                }),
                categories: vec![ObjectRef {
                    id: 1,
                    name: "host-category-name".to_string(),
                }],
                groups: vec![ObjectRef {
                    id: 1,
                    name: "host-group-name".to_string(),
                }],
                is_activated: true,
            }
        );
        Ok(())
    }

    /// a host with only the always-present fields and explicit nulls for
    /// the nullable ones, checking that all the optional fields default
    /// correctly
    #[test]
    fn test_parse_minimal_host() -> Result<(), Box<dyn Error>> {
        let parsed: Host = serde_json::from_str(
            r#"
            {
                "id": 14,
                "name": "minimal-host",
                "alias": null,
                "address": "192.0.2.1",
                "monitoring_server": {
                    "id": 1,
                    "name": "Central"
                },
                "templates": [],
                "normal_check_interval": null,
                "retry_check_interval": null,
                "notification_timeperiod": null,
                "check_timeperiod": null,
                "severity": null,
                "categories": [],
                "groups": [],
                "is_activated": false
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            Host {
                id: 14,
                name: "minimal-host".to_string(),
                alias: None,
                address: "192.0.2.1".to_string(),
                monitoring_server: ObjectRef {
                    id: 1,
                    name: "Central".to_string(),
                },
                templates: vec![],
                normal_check_interval: None,
                retry_check_interval: None,
                notification_timeperiod: None,
                check_timeperiod: None,
                severity: None,
                categories: vec![],
                groups: vec![],
                is_activated: false,
            }
        );
        Ok(())
    }
}
