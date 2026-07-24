//! Configuration endpoints of the Centreon REST API, currently
//! `GET configuration/hosts` which lists the configured hosts,
//! `GET configuration/hosts/groups` which lists the configured host groups,
//! `GET configuration/services` which lists the configured services
//! and `GET configuration/services/groups` which lists the configured
//! service groups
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
/// groups of a [Host] and the hosts, service template, timeperiods,
/// severity and categories of a [Service]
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

/// The endpoint for `GET configuration/hosts/groups`, listing the
/// configured host groups.
///
/// This is a [Pageable] endpoint, use it with
/// `json_response_body_page`, `json_response_body_all_pages`,
/// `json_response_body_all_pages_iter` (blocking) or
/// `json_response_body_all_pages_stream` (async) and [HostGroup] as the
/// result type.
///
/// The fields available to [Search] expressions and [SortBy] are: `id`,
/// `name`, `alias`, `is_activated`, `hostcategory.id` and
/// `hostcategory.name`.
///
/// ```
/// use centreon_api::api::configuration::ListHostGroups;
/// use centreon_api::search::{Search, SortBy};
///
/// # fn main() -> Result<(), centreon_api::Error> {
/// let endpoint = ListHostGroups::builder()
///     .search(Search::like("name", "%MySQL%"))
///     .sort_by(vec![SortBy::ascending("name")])
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Default, Builder)]
#[builder(build_fn(error = "crate::Error"))]
pub struct ListHostGroups {
    /// only return host groups matching this search expression
    #[builder(default, setter(strip_option))]
    search: Option<Search>,
    /// return the host groups sorted by these criteria, in slice order of
    /// priority
    #[builder(default)]
    sort_by: Vec<SortBy>,
}

impl ListHostGroups {
    /// Create a builder for the endpoint.
    #[must_use]
    pub fn builder() -> ListHostGroupsBuilder {
        ListHostGroupsBuilder::default()
    }
}

impl Endpoint for ListHostGroups {
    fn method(&self) -> Method {
        Method::GET
    }

    fn endpoint(&self) -> Cow<'static, str> {
        "configuration/hosts/groups".into()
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

impl ReturnsJsonResponse for ListHostGroups {}
impl Pageable for ListHostGroups {}

/// a configured host group as returned by [ListHostGroups], following the
/// `Configuration.Host.Group` schema of the Centreon OpenAPI spec
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct HostGroup {
    /// the id of the host group
    pub id: u64,
    /// the name of the host group
    pub name: String,
    /// the alias of the host group
    #[serde(default)]
    pub alias: Option<String>,
    /// optional notes pertaining to the host group
    #[serde(default)]
    pub notes: Option<String>,
    /// an optional URL providing more information about the host group
    #[serde(default)]
    pub notes_url: Option<String>,
    /// an optional URL offering more actions to be performed on the host
    /// group, shown in the host group details
    #[serde(default)]
    pub action_url: Option<String>,
    /// the id of the image associated with the host group
    #[serde(default)]
    pub icon_id: Option<u64>,
    /// the id of the image associated with the host group in the statusmap
    /// CGI of the monitoring engine
    #[serde(default)]
    pub icon_map_id: Option<u64>,
    /// the geographical coordinates used by the Centreon Map module to
    /// position the host group on a map
    #[serde(default)]
    pub geo_coords: Option<String>,
    /// the RRD retention duration in days of all the services on hosts in
    /// this host group
    #[serde(default)]
    pub rrd: Option<u64>,
    /// comments on the host group
    #[serde(default)]
    pub comment: Option<String>,
    /// whether the host group is activated
    pub is_activated: bool,
}

/// The endpoint for `GET configuration/services/groups`, listing the
/// configured service groups.
///
/// This is a [Pageable] endpoint, use it with
/// `json_response_body_page`, `json_response_body_all_pages`,
/// `json_response_body_all_pages_iter` (blocking) or
/// `json_response_body_all_pages_stream` (async) and [ServiceGroup] as the
/// result type.
///
/// The fields available to [Search] expressions and [SortBy] are: `id`,
/// `name`, `alias`, `is_activated`, `host.id`, `host.name`,
/// `hostgroup.id`, `hostgroup.name`, `hostcategory.id`,
/// `hostcategory.name`, `servicecategory.id` and `servicecategory.name`.
///
/// ```
/// use centreon_api::api::configuration::ListServiceGroups;
/// use centreon_api::search::{Search, SortBy};
///
/// # fn main() -> Result<(), centreon_api::Error> {
/// let endpoint = ListServiceGroups::builder()
///     .search(Search::like("name", "%MySQL%"))
///     .sort_by(vec![SortBy::ascending("name")])
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Default, Builder)]
#[builder(build_fn(error = "crate::Error"))]
pub struct ListServiceGroups {
    /// only return service groups matching this search expression
    #[builder(default, setter(strip_option))]
    search: Option<Search>,
    /// return the service groups sorted by these criteria, in slice order
    /// of priority
    #[builder(default)]
    sort_by: Vec<SortBy>,
}

impl ListServiceGroups {
    /// Create a builder for the endpoint.
    #[must_use]
    pub fn builder() -> ListServiceGroupsBuilder {
        ListServiceGroupsBuilder::default()
    }
}

impl Endpoint for ListServiceGroups {
    fn method(&self) -> Method {
        Method::GET
    }

    fn endpoint(&self) -> Cow<'static, str> {
        "configuration/services/groups".into()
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

impl ReturnsJsonResponse for ListServiceGroups {}
impl Pageable for ListServiceGroups {}

/// a configured service group as returned by [ListServiceGroups],
/// following the `Configuration.Service.Group` schema of the Centreon
/// OpenAPI spec
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ServiceGroup {
    /// the id of the service group
    pub id: u64,
    /// the name of the service group
    pub name: String,
    /// the alias of the service group
    #[serde(default)]
    pub alias: Option<String>,
    /// the geographical coordinates used by the Centreon Map module to
    /// position the service group on a map
    #[serde(default)]
    pub geo_coords: Option<String>,
    /// comments on the service group
    #[serde(default)]
    pub comment: Option<String>,
    /// whether the service group is activated
    pub is_activated: bool,
}

/// The endpoint for `GET configuration/services`, listing the configured
/// services.
///
/// This is a [Pageable] endpoint, use it with
/// `json_response_body_page`, `json_response_body_all_pages`,
/// `json_response_body_all_pages_iter` (blocking) or
/// `json_response_body_all_pages_stream` (async) and [Service] as the
/// result type.
///
/// The fields available to [Search] expressions and [SortBy] are: `name`,
/// `host.id`, `host.name`, `category.id`, `category.name`, `severity.id`,
/// `severity.name`, `group.id`, `group.name`, `hostgroup.id`,
/// `hostgroup.name`, `hostcategory.id` and `hostcategory.name`.
///
/// ```
/// use centreon_api::api::configuration::ListServices;
/// use centreon_api::search::{Search, SortBy};
///
/// # fn main() -> Result<(), centreon_api::Error> {
/// let endpoint = ListServices::builder()
///     .search(Search::like("host.name", "%web%"))
///     .sort_by(vec![SortBy::ascending("name")])
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Default, Builder)]
#[builder(build_fn(error = "crate::Error"))]
pub struct ListServices {
    /// only return services matching this search expression
    #[builder(default, setter(strip_option))]
    search: Option<Search>,
    /// return the services sorted by these criteria, in slice order of
    /// priority
    #[builder(default)]
    sort_by: Vec<SortBy>,
}

impl ListServices {
    /// Create a builder for the endpoint.
    #[must_use]
    pub fn builder() -> ListServicesBuilder {
        ListServicesBuilder::default()
    }
}

impl Endpoint for ListServices {
    fn method(&self) -> Method {
        Method::GET
    }

    fn endpoint(&self) -> Cow<'static, str> {
        "configuration/services".into()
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

impl ReturnsJsonResponse for ListServices {}
impl Pageable for ListServices {}

/// a reference to a service group a [Service] belongs to, including the
/// host through which the service is a member since a service can be
/// linked to several hosts
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ServiceGroupRef {
    /// the id of the service group
    pub id: u64,
    /// the name of the service group
    pub name: String,
    /// the id of the host whose service is in the service group
    #[serde(default)]
    pub host_id: Option<u64>,
    /// the name of the host whose service is in the service group
    #[serde(default)]
    pub host_name: Option<String>,
}

/// a configured service as returned by [ListServices], following the
/// `FindServicesResponse` schema of the Centreon OpenAPI spec
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Service {
    /// the id of the service
    pub id: u64,
    /// the name of the service
    pub name: String,
    /// the hosts the service is linked to
    #[serde(default)]
    pub hosts: Vec<ObjectRef>,
    /// the service template the service is based on
    #[serde(default)]
    pub service_template: Option<ObjectRef>,
    /// the timeperiod during which the service is checked
    #[serde(default)]
    pub check_timeperiod: Option<ObjectRef>,
    /// the timeperiod during which notifications are sent for the service
    #[serde(default)]
    pub notification_timeperiod: Option<ObjectRef>,
    /// the severity assigned to the service
    #[serde(default)]
    pub severity: Option<ObjectRef>,
    /// the service categories the service belongs to
    #[serde(default)]
    pub categories: Vec<ObjectRef>,
    /// the service groups the service belongs to, per host the service is
    /// linked to
    #[serde(default)]
    pub groups: Vec<ServiceGroupRef>,
    /// the number of time units (60 seconds with the default time unit)
    /// between regularly scheduled checks of the service
    #[serde(default)]
    pub normal_check_interval: Option<u64>,
    /// the number of time units (60 seconds with the default time unit) to
    /// wait before scheduling a re-check after a non-OK state was detected
    #[serde(default)]
    pub retry_check_interval: Option<u64>,
    /// whether the service is activated
    pub is_activated: bool,
}

#[cfg(test)]
mod test {
    use super::{
        Host, HostGroup, ListHostGroups, ListHosts, ListServiceGroups, ListServices, ObjectRef,
        Service, ServiceGroup, ServiceGroupRef,
    };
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

    #[test]
    fn test_list_host_groups_endpoint_defaults() -> Result<(), Box<dyn Error>> {
        let endpoint = ListHostGroups::builder().build()?;
        assert_eq!(endpoint.method(), Method::GET);
        assert_eq!(endpoint.endpoint(), "configuration/hosts/groups");
        assert!(
            endpoint.body()?.is_none(),
            "list host groups should not have a request body"
        );
        let mut url = url::Url::parse("https://example.com/centreon/api/latest/")?;
        url = url.join(&endpoint.endpoint())?;
        endpoint.parameters().add_to_url(&mut url);
        assert_eq!(
            url.as_str(),
            "https://example.com/centreon/api/latest/configuration/hosts/groups",
            "an unfiltered listing should not have any query parameters"
        );
        Ok(())
    }

    #[test]
    fn test_list_host_groups_parameters() -> Result<(), Box<dyn Error>> {
        let endpoint = ListHostGroups::builder()
            .search(Search::like("name", "%MySQL%"))
            .sort_by(vec![
                SortBy::ascending("hostcategory.name"),
                SortBy::ascending("name"),
            ])
            .build()?;
        let mut url =
            url::Url::parse("https://example.com/centreon/api/latest/configuration/hosts/groups")?;
        endpoint.parameters().add_to_url(&mut url);
        let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        assert_eq!(
            pairs,
            vec![
                (
                    "search".to_string(),
                    r#"{"name":{"$lk":"%MySQL%"}}"#.to_string()
                ),
                (
                    "sort_by".to_string(),
                    r#"{"hostcategory.name":"ASC","name":"ASC"}"#.to_string()
                ),
            ]
        );
        Ok(())
    }

    /// a host group based on the field examples of the
    /// `Configuration.Host.Group` schema in the Centreon OpenAPI spec
    /// (`centreon/doc/API/centreon-api.yaml` on the 24.10.x branch)
    #[test]
    fn test_parse_host_group() -> Result<(), Box<dyn Error>> {
        let parsed: HostGroup = serde_json::from_str(
            r#"
            {
                "id": 1,
                "name": "MySQL-Servers",
                "alias": "All MySQL Servers",
                "notes": "my notes",
                "notes_url": "notes url",
                "action_url": "action url",
                "icon_id": 1,
                "icon_map_id": 1,
                "geo_coords": "48.51,2.20",
                "rrd": 2,
                "comment": "a comment",
                "is_activated": true
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            HostGroup {
                id: 1,
                name: "MySQL-Servers".to_string(),
                alias: Some("All MySQL Servers".to_string()),
                notes: Some("my notes".to_string()),
                notes_url: Some("notes url".to_string()),
                action_url: Some("action url".to_string()),
                icon_id: Some(1),
                icon_map_id: Some(1),
                geo_coords: Some("48.51,2.20".to_string()),
                rrd: Some(2),
                comment: Some("a comment".to_string()),
                is_activated: true,
            }
        );
        Ok(())
    }

    /// a host group with only the always-present fields and explicit nulls
    /// for the nullable ones, checking that all the optional fields
    /// default correctly
    #[test]
    fn test_parse_minimal_host_group() -> Result<(), Box<dyn Error>> {
        let parsed: HostGroup = serde_json::from_str(
            r#"
            {
                "id": 53,
                "name": "minimal-host-group",
                "alias": null,
                "notes": null,
                "notes_url": null,
                "action_url": null,
                "icon_id": null,
                "icon_map_id": null,
                "geo_coords": null,
                "rrd": null,
                "comment": null,
                "is_activated": false
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            HostGroup {
                id: 53,
                name: "minimal-host-group".to_string(),
                alias: None,
                notes: None,
                notes_url: None,
                action_url: None,
                icon_id: None,
                icon_map_id: None,
                geo_coords: None,
                rrd: None,
                comment: None,
                is_activated: false,
            }
        );
        Ok(())
    }

    #[test]
    fn test_list_service_groups_endpoint_defaults() -> Result<(), Box<dyn Error>> {
        let endpoint = ListServiceGroups::builder().build()?;
        assert_eq!(endpoint.method(), Method::GET);
        assert_eq!(endpoint.endpoint(), "configuration/services/groups");
        assert!(
            endpoint.body()?.is_none(),
            "list service groups should not have a request body"
        );
        let mut url = url::Url::parse("https://example.com/centreon/api/latest/")?;
        url = url.join(&endpoint.endpoint())?;
        endpoint.parameters().add_to_url(&mut url);
        assert_eq!(
            url.as_str(),
            "https://example.com/centreon/api/latest/configuration/services/groups",
            "an unfiltered listing should not have any query parameters"
        );
        Ok(())
    }

    #[test]
    fn test_list_service_groups_parameters() -> Result<(), Box<dyn Error>> {
        let endpoint = ListServiceGroups::builder()
            .search(Search::like("hostgroup.name", "%web%"))
            .sort_by(vec![SortBy::ascending("name")])
            .build()?;
        let mut url = url::Url::parse(
            "https://example.com/centreon/api/latest/configuration/services/groups",
        )?;
        endpoint.parameters().add_to_url(&mut url);
        let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        assert_eq!(
            pairs,
            vec![
                (
                    "search".to_string(),
                    r#"{"hostgroup.name":{"$lk":"%web%"}}"#.to_string()
                ),
                ("sort_by".to_string(), r#"{"name":"ASC"}"#.to_string()),
            ]
        );
        Ok(())
    }

    /// a service group based on the field examples of the
    /// `Configuration.Service.Group` schema in the Centreon OpenAPI spec
    /// (`centreon/doc/API/centreon-api.yaml` on the 24.10.x branch)
    #[test]
    fn test_parse_service_group() -> Result<(), Box<dyn Error>> {
        let parsed: ServiceGroup = serde_json::from_str(
            r#"
            {
                "id": 1,
                "name": "MySQL-Servers",
                "alias": "All MySQL Servers",
                "geo_coords": "48.51,2.20",
                "comment": "a comment",
                "is_activated": true
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            ServiceGroup {
                id: 1,
                name: "MySQL-Servers".to_string(),
                alias: Some("All MySQL Servers".to_string()),
                geo_coords: Some("48.51,2.20".to_string()),
                comment: Some("a comment".to_string()),
                is_activated: true,
            }
        );
        Ok(())
    }

    /// a service group with only the always-present fields and explicit
    /// nulls for the nullable ones, checking that all the optional fields
    /// default correctly
    #[test]
    fn test_parse_minimal_service_group() -> Result<(), Box<dyn Error>> {
        let parsed: ServiceGroup = serde_json::from_str(
            r#"
            {
                "id": 27,
                "name": "minimal-service-group",
                "alias": null,
                "geo_coords": null,
                "comment": null,
                "is_activated": false
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            ServiceGroup {
                id: 27,
                name: "minimal-service-group".to_string(),
                alias: None,
                geo_coords: None,
                comment: None,
                is_activated: false,
            }
        );
        Ok(())
    }

    #[test]
    fn test_list_services_endpoint_defaults() -> Result<(), Box<dyn Error>> {
        let endpoint = ListServices::builder().build()?;
        assert_eq!(endpoint.method(), Method::GET);
        assert_eq!(endpoint.endpoint(), "configuration/services");
        assert!(
            endpoint.body()?.is_none(),
            "list services should not have a request body"
        );
        let mut url = url::Url::parse("https://example.com/centreon/api/latest/")?;
        url = url.join(&endpoint.endpoint())?;
        endpoint.parameters().add_to_url(&mut url);
        assert_eq!(
            url.as_str(),
            "https://example.com/centreon/api/latest/configuration/services",
            "an unfiltered listing should not have any query parameters"
        );
        Ok(())
    }

    #[test]
    fn test_list_services_parameters() -> Result<(), Box<dyn Error>> {
        let endpoint = ListServices::builder()
            .search(Search::like("host.name", "%web%"))
            .sort_by(vec![
                SortBy::ascending("host.name"),
                SortBy::ascending("name"),
            ])
            .build()?;
        let mut url =
            url::Url::parse("https://example.com/centreon/api/latest/configuration/services")?;
        endpoint.parameters().add_to_url(&mut url);
        let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        assert_eq!(
            pairs,
            vec![
                (
                    "search".to_string(),
                    r#"{"host.name":{"$lk":"%web%"}}"#.to_string()
                ),
                (
                    "sort_by".to_string(),
                    r#"{"host.name":"ASC","name":"ASC"}"#.to_string()
                ),
            ]
        );
        Ok(())
    }

    /// a service based on the field examples of the `FindServicesResponse`
    /// schema in the Centreon OpenAPI spec
    /// (`Configuration/Service/Schema/FindServicesResponse.yaml` in
    /// `centreon/doc/API/latest/onPremise`)
    #[test]
    fn test_parse_service() -> Result<(), Box<dyn Error>> {
        let parsed: Service = serde_json::from_str(
            r#"
            {
                "id": 1,
                "name": "generic-service",
                "hosts": [
                    {
                        "id": 1,
                        "name": "Centreon-Server"
                    }
                ],
                "service_template": {
                    "id": 2,
                    "name": "Ping-LAN"
                },
                "check_timeperiod": {
                    "id": 1,
                    "name": "24x7"
                },
                "notification_timeperiod": {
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
                        "name": "service-category-name"
                    }
                ],
                "groups": [
                    {
                        "id": 12,
                        "name": "sg-name",
                        "host_id": 12,
                        "host_name": "host-name"
                    }
                ],
                "normal_check_interval": 5,
                "retry_check_interval": 1,
                "is_activated": true
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            Service {
                id: 1,
                name: "generic-service".to_string(),
                hosts: vec![ObjectRef {
                    id: 1,
                    name: "Centreon-Server".to_string(),
                }],
                service_template: Some(ObjectRef {
                    id: 2,
                    name: "Ping-LAN".to_string(),
                }),
                check_timeperiod: Some(ObjectRef {
                    id: 1,
                    name: "24x7".to_string(),
                }),
                notification_timeperiod: Some(ObjectRef {
                    id: 1,
                    name: "24x7".to_string(),
                }),
                severity: Some(ObjectRef {
                    id: 1,
                    name: "Priority 1".to_string(),
                }),
                categories: vec![ObjectRef {
                    id: 1,
                    name: "service-category-name".to_string(),
                }],
                groups: vec![ServiceGroupRef {
                    id: 12,
                    name: "sg-name".to_string(),
                    host_id: Some(12),
                    host_name: Some("host-name".to_string()),
                }],
                normal_check_interval: Some(5),
                retry_check_interval: Some(1),
                is_activated: true,
            }
        );
        Ok(())
    }

    /// a service with only the always-present fields and explicit nulls
    /// for the nullable ones, checking that all the optional fields
    /// default correctly
    #[test]
    fn test_parse_minimal_service() -> Result<(), Box<dyn Error>> {
        let parsed: Service = serde_json::from_str(
            r#"
            {
                "id": 42,
                "name": "minimal-service",
                "hosts": [],
                "service_template": null,
                "check_timeperiod": null,
                "notification_timeperiod": null,
                "severity": null,
                "categories": [],
                "groups": [],
                "normal_check_interval": null,
                "retry_check_interval": null,
                "is_activated": false
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            Service {
                id: 42,
                name: "minimal-service".to_string(),
                hosts: vec![],
                service_template: None,
                check_timeperiod: None,
                notification_timeperiod: None,
                severity: None,
                categories: vec![],
                groups: vec![],
                normal_check_interval: None,
                retry_check_interval: None,
                is_activated: false,
            }
        );
        Ok(())
    }
}
