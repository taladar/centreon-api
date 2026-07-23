//! Monitoring endpoints of the Centreon REST API: `GET
//! monitoring/resources` which lists hosts and services with their
//! realtime status in a unified resource representation, `GET
//! monitoring/acknowledgements` which lists host and service
//! acknowledgements, the `POST` endpoints acknowledging a host or
//! service, `GET monitoring/downtimes` which lists host and service
//! downtimes, the `POST` endpoints scheduling a downtime on a host or
//! service and the `DELETE` endpoint cancelling a downtime
//!
//! The resource listing is the endpoint behind the Resource Status page
//! of the Centreon web UI and the main consumer of the search DSL
//! ([Search]), the sort DSL ([SortBy]) and the pagination request methods

use std::borrow::Cow;

use derive_builder::Builder;
use reqwest::Method;
use serde::{Deserialize, Serialize};

use crate::api::{Endpoint, Pageable, QueryParams, ReturnsJsonResponse};
use crate::search::{Search, SortBy};

/// the type of a [Resource], used both in the `types` filter parameter of
/// [ListResources] and in the `type` fields of the response
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceType {
    /// a host
    #[serde(rename = "host")]
    Host,
    /// a service
    #[serde(rename = "service")]
    Service,
    /// a meta service
    #[serde(rename = "metaservice")]
    Metaservice,
    /// an anomaly detection service, only present on instances with the
    /// Anomaly Detection module installed
    #[serde(rename = "anomaly-detection")]
    AnomalyDetection,
}

/// the state to filter [Resource]s by in the `states` parameter of
/// [ListResources]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceState {
    /// resources with a problem status that is neither acknowledged nor in
    /// a downtime
    UnhandledProblems,
    /// resources with a problem status
    ResourcesProblems,
    /// resources in a downtime
    InDowntime,
    /// acknowledged resources
    Acknowledged,
    /// all resources
    All,
}

/// the name of a resource status, used both in the `statuses` filter
/// parameter of [ListResources] and in the `name` field of a
/// [ResourceStatus]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ResourceStatusName {
    /// a service status of OK
    Ok,
    /// a host status of UP
    Up,
    /// a service status of WARNING
    Warning,
    /// a host status of DOWN
    Down,
    /// a service status of CRITICAL
    Critical,
    /// a host status of UNREACHABLE
    Unreachable,
    /// a service status of UNKNOWN
    Unknown,
    /// a host or service that has not been checked yet
    Pending,
}

/// the status type to filter [Resource]s by in the `status_types`
/// parameter of [ListResources], i.e. whether the status is confirmed by
/// having occurred for the configured number of consecutive checks
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StatusType {
    /// the status changed in a recent check but has not been confirmed by
    /// the configured number of consecutive checks yet
    Soft,
    /// the status has been confirmed by the configured number of
    /// consecutive checks
    Hard,
}

/// The endpoint for `GET monitoring/resources`, listing hosts and services
/// with their realtime status.
///
/// This is a [Pageable] endpoint, use it with
/// `json_response_body_page`, `json_response_body_all_pages`,
/// `json_response_body_all_pages_iter` (blocking) or
/// `json_response_body_all_pages_stream` (async) and [Resource] as the
/// result type.
///
/// The fields available to [Search] expressions and
/// [SortBy] are: `id`, `name`, `alias`, `fqdn`,
/// `type`, `status_code`, `status`, `action_url`, `notes_label`,
/// `notes_url`, `parent_name`, `parent_status`, `in_downtime`,
/// `acknowledged`, `last_status_change`, `tries`, `last_check`,
/// `information`, `monitoring_server_name` and `status_types`; searching
/// (but not sorting) additionally supports `h.name`, `h.alias`,
/// `h.address`, `h.fqdn` and `s.description`.
///
/// ```
/// use centreon_api::api::monitoring::{ListResources, ResourceStatusName, ResourceType};
/// use centreon_api::search::{Search, SortBy};
///
/// # fn main() -> Result<(), centreon_api::Error> {
/// let endpoint = ListResources::builder()
///     .types(vec![ResourceType::Service])
///     .statuses(vec![ResourceStatusName::Critical, ResourceStatusName::Warning])
///     .search(Search::like("h.name", "%web%"))
///     .sort_by(vec![SortBy::ascending("name")])
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Default, Builder)]
#[builder(build_fn(error = "crate::Error"))]
pub struct ListResources {
    /// only return resources of these types
    #[builder(default)]
    types: Vec<ResourceType>,
    /// only return resources in these states
    #[builder(default)]
    states: Vec<ResourceState>,
    /// only return resources with these statuses
    #[builder(default)]
    statuses: Vec<ResourceStatusName>,
    /// only return resources whose status is of these status types
    #[builder(default)]
    status_types: Vec<StatusType>,
    /// only return resources belonging to host groups with these names
    #[builder(default)]
    hostgroup_names: Vec<String>,
    /// only return resources belonging to service groups with these names
    #[builder(default)]
    servicegroup_names: Vec<String>,
    /// only return resources belonging to host categories with these names
    #[builder(default)]
    host_category_names: Vec<String>,
    /// only return resources belonging to service categories with these
    /// names
    #[builder(default)]
    service_category_names: Vec<String>,
    /// only return resources with host severities with these names
    #[builder(default)]
    host_severity_names: Vec<String>,
    /// only return resources with service severities with these names
    #[builder(default)]
    service_severity_names: Vec<String>,
    /// only return resources with host severities with these levels
    #[builder(default)]
    host_severity_levels: Vec<u64>,
    /// only return resources with service severities with these levels
    #[builder(default)]
    service_severity_levels: Vec<u64>,
    /// only return resources monitored by the monitoring servers (pollers)
    /// with these names
    #[builder(default)]
    monitoring_server_names: Vec<String>,
    /// only return resources matching this search expression
    #[builder(default, setter(strip_option))]
    search: Option<Search>,
    /// return the resources sorted by these criteria, in slice order of
    /// priority
    #[builder(default)]
    sort_by: Vec<SortBy>,
}

impl ListResources {
    /// Create a builder for the endpoint.
    #[must_use]
    pub fn builder() -> ListResourcesBuilder {
        ListResourcesBuilder::default()
    }
}

/// serialize the values as a JSON array (e.g. `["host","service"]`) into
/// the given query parameter, leaving the parameter out entirely if the
/// list of values is empty
#[expect(
    clippy::unwrap_used,
    reason = "serializing slices of plain strings, integers and fieldless enums to JSON can not fail"
)]
fn push_json_array_param<T>(params: &mut QueryParams<'_>, key: &'static str, values: &[T])
where
    T: Serialize,
{
    if values.is_empty() {
        return;
    }
    params.push(key, serde_json::to_string(values).unwrap());
}

impl Endpoint for ListResources {
    fn method(&self) -> Method {
        Method::GET
    }

    fn endpoint(&self) -> Cow<'static, str> {
        "monitoring/resources".into()
    }

    fn parameters(&self) -> QueryParams<'_> {
        let mut params = QueryParams::default();
        push_json_array_param(&mut params, "types", &self.types);
        push_json_array_param(&mut params, "states", &self.states);
        push_json_array_param(&mut params, "statuses", &self.statuses);
        push_json_array_param(&mut params, "status_types", &self.status_types);
        push_json_array_param(&mut params, "hostgroup_names", &self.hostgroup_names);
        push_json_array_param(&mut params, "servicegroup_names", &self.servicegroup_names);
        push_json_array_param(
            &mut params,
            "host_category_names",
            &self.host_category_names,
        );
        push_json_array_param(
            &mut params,
            "service_category_names",
            &self.service_category_names,
        );
        push_json_array_param(
            &mut params,
            "host_severity_names",
            &self.host_severity_names,
        );
        push_json_array_param(
            &mut params,
            "service_severity_names",
            &self.service_severity_names,
        );
        push_json_array_param(
            &mut params,
            "host_severity_levels",
            &self.host_severity_levels,
        );
        push_json_array_param(
            &mut params,
            "service_severity_levels",
            &self.service_severity_levels,
        );
        push_json_array_param(
            &mut params,
            "monitoring_server_names",
            &self.monitoring_server_names,
        );
        params.push_opt("search", self.search.as_ref());
        if !self.sort_by.is_empty() {
            params.push("sort_by", self.sort_by.as_slice());
        }
        params
    }
}

impl ReturnsJsonResponse for ListResources {}
impl Pageable for ListResources {}

/// the status of a [Resource] or [ResourceParent]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct ResourceStatus {
    /// the status code, 0 for UP/OK, 1 for DOWN/WARNING, 2 for
    /// UNREACHABLE/CRITICAL, 3 for UNKNOWN and 4 for PENDING
    pub code: u64,
    /// the status name
    pub name: ResourceStatusName,
    /// the display severity of the status, 1 for DOWN/CRITICAL, 2 for
    /// WARNING, 3 for UNKNOWN/UNREACHABLE, 4 for PENDING and 5 for UP/OK
    pub severity_code: u64,
}

/// an icon attached to a [Resource] or [ResourceSeverity]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ResourceIcon {
    /// the id of the icon media image
    #[serde(default)]
    pub id: Option<u64>,
    /// the name of the icon
    #[serde(default)]
    pub name: Option<String>,
    /// the URL of the icon image
    #[serde(default)]
    pub url: Option<String>,
}

/// the web UI URIs related to a [Resource] in [ResourceLinks]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ResourceLinksUris {
    /// the URI of the configuration page for the resource
    #[serde(default)]
    pub configuration: Option<String>,
    /// the URI of the event log page for the resource
    #[serde(default)]
    pub logs: Option<String>,
    /// the URI of the reporting page for the resource
    #[serde(default)]
    pub reporting: Option<String>,
}

/// the API endpoints related to a [Resource] in [ResourceLinks]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ResourceLinksEndpoints {
    /// the endpoint returning the full details of the resource
    #[serde(default)]
    pub details: Option<String>,
    /// the endpoint returning the timeline of the resource
    #[serde(default)]
    pub timeline: Option<String>,
    /// the endpoint returning the status graph of the resource
    #[serde(default)]
    pub status_graph: Option<String>,
    /// the endpoint returning the performance graph of the resource
    #[serde(default)]
    pub performance_graph: Option<String>,
    /// the endpoint returning the current acknowledgement of the resource
    #[serde(default)]
    pub acknowledgement: Option<String>,
    /// the endpoint returning the current downtimes of the resource
    #[serde(default)]
    pub downtime: Option<String>,
    /// the endpoint returning the notification policy of the resource
    #[serde(default)]
    pub notification_policy: Option<String>,
    /// the endpoint used to schedule a check of the resource
    #[serde(default)]
    pub check: Option<String>,
}

/// the external URLs configured for a [Resource] in [ResourceLinks]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ResourceLinksExternals {
    /// the configured action URL of the resource
    #[serde(default)]
    pub action_url: Option<String>,
    /// the configured notes of the resource
    #[serde(default)]
    pub notes: Option<ResourceNotes>,
}

/// the configured notes of a [Resource] in [ResourceLinksExternals]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ResourceNotes {
    /// the label of the notes link
    #[serde(default)]
    pub label: Option<String>,
    /// the URL of the notes link
    #[serde(default)]
    pub url: Option<String>,
}

/// the links related to a [Resource] or [ResourceParent]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ResourceLinks {
    /// the web UI URIs related to the resource
    #[serde(default)]
    pub uris: Option<ResourceLinksUris>,
    /// the API endpoints related to the resource
    #[serde(default)]
    pub endpoints: Option<ResourceLinksEndpoints>,
    /// the external URLs configured for the resource
    #[serde(default)]
    pub externals: Option<ResourceLinksExternals>,
}

/// the severity assigned to a [Resource]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ResourceSeverity {
    /// the id of the severity
    pub id: u64,
    /// the name of the severity
    pub name: String,
    /// whether this is a host or a service severity
    #[serde(default, rename = "type")]
    pub severity_type: Option<String>,
    /// the level of the severity
    #[serde(default)]
    pub level: Option<u64>,
    /// the icon of the severity
    #[serde(default)]
    pub icon: Option<ResourceIcon>,
}

/// the parent of a [Resource], e.g. the host a service belongs to
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ResourceParent {
    /// the unique id of the parent resource combining type prefix and id,
    /// e.g. `h14`
    #[serde(default)]
    pub uuid: Option<String>,
    /// the type of the parent resource
    #[serde(rename = "type")]
    pub resource_type: ResourceType,
    /// the short (one-letter) name of the parent resource type, e.g. `h`
    #[serde(default)]
    pub short_type: Option<String>,
    /// the id of the parent resource
    pub id: u64,
    /// the name of the parent resource
    pub name: String,
    /// the alias of the parent resource
    #[serde(default)]
    pub alias: Option<String>,
    /// the fully qualified domain name or IP address of the parent
    /// resource
    #[serde(default)]
    pub fqdn: Option<String>,
    /// the links related to the parent resource
    #[serde(default)]
    pub links: Option<ResourceLinks>,
    /// the status of the parent resource
    #[serde(default)]
    pub status: Option<ResourceStatus>,
}

/// a host or service with its realtime status as returned by
/// [ListResources]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Resource {
    /// the unique id of the resource combining type prefixes and ids,
    /// e.g. `h14-s31`
    pub uuid: String,
    /// the type of the resource
    #[serde(rename = "type")]
    pub resource_type: ResourceType,
    /// the short (one-letter) name of the resource type, e.g. `s`
    #[serde(default)]
    pub short_type: Option<String>,
    /// the id of the resource (the host id for hosts, the service id for
    /// services)
    pub id: u64,
    /// the id of the host behind the resource
    #[serde(default)]
    pub host_id: Option<u64>,
    /// the id of the service behind the resource, null for hosts
    #[serde(default)]
    pub service_id: Option<u64>,
    /// the name of the resource
    pub name: String,
    /// the alias of the resource
    #[serde(default)]
    pub alias: Option<String>,
    /// the fully qualified domain name or IP address of the resource
    #[serde(default)]
    pub fqdn: Option<String>,
    /// the links related to the resource
    #[serde(default)]
    pub links: Option<ResourceLinks>,
    /// the name of the monitoring server (poller) monitoring the resource
    #[serde(default)]
    pub monitoring_server_name: Option<String>,
    /// the icon of the resource
    #[serde(default)]
    pub icon: Option<ResourceIcon>,
    /// the parent of the resource, e.g. the host a service belongs to,
    /// null for hosts
    #[serde(default)]
    pub parent: Option<ResourceParent>,
    /// the status of the resource
    #[serde(default)]
    pub status: Option<ResourceStatus>,
    /// whether the resource is in a downtime
    #[serde(default)]
    pub is_in_downtime: bool,
    /// whether the resource is acknowledged
    #[serde(default)]
    pub is_acknowledged: bool,
    /// the human-readable duration since the last status change,
    /// e.g. `2h 3m`
    #[serde(default)]
    pub duration: Option<String>,
    /// the date of the last status change
    #[serde(
        default,
        deserialize_with = "crate::serde::deserialize_optional_centreon_timestamp"
    )]
    pub last_status_change: Option<time::OffsetDateTime>,
    /// the date of the last time the resource had no issue
    #[serde(
        default,
        deserialize_with = "crate::serde::deserialize_optional_centreon_timestamp"
    )]
    pub last_time_with_no_issue: Option<time::OffsetDateTime>,
    /// the human-readable number of check tries, e.g. `3/3 (H)`
    #[serde(default)]
    pub tries: Option<String>,
    /// the human-readable duration since the last check, e.g. `1m 26s`
    #[serde(default)]
    pub last_check: Option<String>,
    /// the output of the last check of the resource
    #[serde(default)]
    pub information: Option<String>,
    /// whether active checks are enabled for the resource
    #[serde(default)]
    pub has_active_checks_enabled: Option<bool>,
    /// whether passive checks are enabled for the resource
    #[serde(default)]
    pub has_passive_checks_enabled: Option<bool>,
    /// the performance data of the last check of the resource
    #[serde(default)]
    pub performance_data: Option<String>,
    /// whether notifications are enabled for the resource
    #[serde(default)]
    pub is_notification_enabled: Option<bool>,
    /// the severity assigned to the resource
    #[serde(default)]
    pub severity: Option<ResourceSeverity>,
}

/// The endpoint for `GET monitoring/acknowledgements`, listing the
/// acknowledgements of both hosts and services.
///
/// This is a [Pageable] endpoint, use it with
/// `json_response_body_page`, `json_response_body_all_pages`,
/// `json_response_body_all_pages_iter` (blocking) or
/// `json_response_body_all_pages_stream` (async) and [Acknowledgement]
/// as the result type.
///
/// ```
/// use centreon_api::api::monitoring::ListAcknowledgements;
/// use centreon_api::search::{Search, SortBy};
///
/// # fn main() -> Result<(), centreon_api::Error> {
/// let endpoint = ListAcknowledgements::builder()
///     .search(Search::equal("host_id", 14))
///     .sort_by(vec![SortBy::descending("entry_time")])
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Default, Builder)]
#[builder(build_fn(error = "crate::Error"))]
pub struct ListAcknowledgements {
    /// only return acknowledgements matching this search expression
    #[builder(default, setter(strip_option))]
    search: Option<Search>,
    /// return the acknowledgements sorted by these criteria, in slice
    /// order of priority
    #[builder(default)]
    sort_by: Vec<SortBy>,
}

impl ListAcknowledgements {
    /// Create a builder for the endpoint.
    #[must_use]
    pub fn builder() -> ListAcknowledgementsBuilder {
        ListAcknowledgementsBuilder::default()
    }
}

impl Endpoint for ListAcknowledgements {
    fn method(&self) -> Method {
        Method::GET
    }

    fn endpoint(&self) -> Cow<'static, str> {
        "monitoring/acknowledgements".into()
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

impl ReturnsJsonResponse for ListAcknowledgements {}
impl Pageable for ListAcknowledgements {}

/// a host or service acknowledgement as returned by [ListAcknowledgements],
/// following the `Acknowledgement.Host`/`Acknowledgement.Service` schemas
/// of the Centreon OpenAPI spec
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Acknowledgement {
    /// the id of the acknowledgement
    pub id: u64,
    /// the id of the acknowledged host
    pub host_id: u64,
    /// the id of the acknowledged service, null or missing for host
    /// acknowledgements
    #[serde(default)]
    pub service_id: Option<u64>,
    /// the id of the poller monitoring the acknowledged resource
    #[serde(default)]
    pub poller_id: Option<u64>,
    /// the id of the contact who requested the acknowledgement
    #[serde(default)]
    pub author_id: Option<u64>,
    /// the name of the contact who requested the acknowledgement
    #[serde(default)]
    pub author_name: Option<String>,
    /// the comment describing the acknowledgement
    #[serde(default)]
    pub comment: Option<String>,
    /// the date the acknowledgement was requested
    #[serde(
        default,
        deserialize_with = "crate::serde::deserialize_optional_centreon_timestamp"
    )]
    pub entry_time: Option<time::OffsetDateTime>,
    /// the date the cancellation of the acknowledgement was requested,
    /// null while the acknowledgement is active
    #[serde(
        default,
        deserialize_with = "crate::serde::deserialize_optional_centreon_timestamp"
    )]
    pub deletion_time: Option<time::OffsetDateTime>,
    /// whether notification is sent to the contacts linked to the host or
    /// service
    #[serde(default)]
    pub is_notify_contacts: Option<bool>,
    /// whether the acknowledgement is maintained when the scheduler
    /// restarts
    #[serde(default)]
    pub is_persistent_comment: Option<bool>,
    /// whether the acknowledgement is maintained when the status changes
    /// to another non-OK status
    #[serde(default)]
    pub is_sticky: Option<bool>,
    /// the state of the acknowledged resource when it was acknowledged,
    /// 1 for WARNING, 2 for CRITICAL and 3 for UNKNOWN
    #[serde(default)]
    pub state: Option<u64>,
}

/// the request body shared by [AddHostAcknowledgement] (which additionally
/// serializes `with_services`) and [AddServiceAcknowledgement], following
/// the `Acknowledgement.Host.Add`/`Acknowledgement.Service.Add` schemas of
/// the Centreon OpenAPI spec
///
/// the optional flags are left out of the body entirely when unset so the
/// Centreon server-side defaults apply
#[derive(Debug, Serialize)]
struct AcknowledgementAddBody<'a> {
    /// the comment describing the acknowledgement
    comment: &'a str,
    /// whether notification is sent to the contacts linked to the host or
    /// service
    #[serde(skip_serializing_if = "Option::is_none")]
    is_notify_contacts: Option<bool>,
    /// whether the acknowledgement is maintained when the scheduler
    /// restarts
    #[serde(skip_serializing_if = "Option::is_none")]
    is_persistent_comment: Option<bool>,
    /// whether the acknowledgement is maintained when the status changes
    /// to another non-OK status
    #[serde(skip_serializing_if = "Option::is_none")]
    is_sticky: Option<bool>,
    /// whether to also acknowledge all services of the host, only used by
    /// [AddHostAcknowledgement]
    #[serde(skip_serializing_if = "Option::is_none")]
    with_services: Option<bool>,
}

/// serialize a request body value (e.g. an [AcknowledgementAddBody] or a
/// [DowntimeAddBody]) into the `(mime type, data)` pair returned by
/// [Endpoint::body]
fn json_body<T>(body: &T) -> Result<Option<(&'static str, Vec<u8>)>, crate::Error>
where
    T: Serialize,
{
    let mut data = Vec::new();
    let mut serializer = serde_json::Serializer::new(&mut data);
    serde_path_to_error::serialize(body, &mut serializer)?;
    Ok(Some(("application/json", data)))
}

/// The endpoint for `POST monitoring/hosts/{host_id}/acknowledgements`,
/// acknowledging the current problem status of a host.
///
/// The request returns no response body (204), use it with
/// `ignore_response_body`.
///
/// ```
/// use centreon_api::api::monitoring::AddHostAcknowledgement;
///
/// # fn main() -> Result<(), centreon_api::Error> {
/// let endpoint = AddHostAcknowledgement::builder()
///     .host_id(14)
///     .comment("network maintenance, being worked on")
///     .is_sticky(true)
///     .with_services(true)
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Builder)]
#[builder(build_fn(error = "crate::Error"))]
pub struct AddHostAcknowledgement<'a> {
    /// the id of the host to acknowledge
    host_id: u64,
    /// the comment describing the acknowledgement
    #[builder(setter(into))]
    comment: Cow<'a, str>,
    /// whether notification is sent to the contacts linked to the host,
    /// leaving this unset uses the Centreon server-side default
    #[builder(default, setter(strip_option))]
    is_notify_contacts: Option<bool>,
    /// whether the acknowledgement is maintained when the scheduler
    /// restarts, leaving this unset uses the Centreon server-side default
    #[builder(default, setter(strip_option))]
    is_persistent_comment: Option<bool>,
    /// whether the acknowledgement is maintained when the status changes
    /// to another non-OK status, leaving this unset uses the Centreon
    /// server-side default
    #[builder(default, setter(strip_option))]
    is_sticky: Option<bool>,
    /// whether to also acknowledge all services of the host, leaving this
    /// unset uses the Centreon server-side default
    #[builder(default, setter(strip_option))]
    with_services: Option<bool>,
}

impl<'a> AddHostAcknowledgement<'a> {
    /// Create a builder for the endpoint.
    #[must_use]
    pub fn builder() -> AddHostAcknowledgementBuilder<'a> {
        AddHostAcknowledgementBuilder::default()
    }
}

impl Endpoint for AddHostAcknowledgement<'_> {
    fn method(&self) -> Method {
        Method::POST
    }

    fn endpoint(&self) -> Cow<'static, str> {
        format!("monitoring/hosts/{}/acknowledgements", self.host_id).into()
    }

    fn body(&self) -> Result<Option<(&'static str, Vec<u8>)>, crate::Error> {
        json_body(&AcknowledgementAddBody {
            comment: &self.comment,
            is_notify_contacts: self.is_notify_contacts,
            is_persistent_comment: self.is_persistent_comment,
            is_sticky: self.is_sticky,
            with_services: self.with_services,
        })
    }
}

/// The endpoint for
/// `POST monitoring/hosts/{host_id}/services/{service_id}/acknowledgements`,
/// acknowledging the current problem status of a service.
///
/// The request returns no response body (204), use it with
/// `ignore_response_body`.
///
/// ```
/// use centreon_api::api::monitoring::AddServiceAcknowledgement;
///
/// # fn main() -> Result<(), centreon_api::Error> {
/// let endpoint = AddServiceAcknowledgement::builder()
///     .host_id(14)
///     .service_id(31)
///     .comment("disk being replaced")
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Builder)]
#[builder(build_fn(error = "crate::Error"))]
pub struct AddServiceAcknowledgement<'a> {
    /// the id of the host the service to acknowledge belongs to
    host_id: u64,
    /// the id of the service to acknowledge
    service_id: u64,
    /// the comment describing the acknowledgement
    #[builder(setter(into))]
    comment: Cow<'a, str>,
    /// whether notification is sent to the contacts linked to the service,
    /// leaving this unset uses the Centreon server-side default
    #[builder(default, setter(strip_option))]
    is_notify_contacts: Option<bool>,
    /// whether the acknowledgement is maintained when the scheduler
    /// restarts, leaving this unset uses the Centreon server-side default
    #[builder(default, setter(strip_option))]
    is_persistent_comment: Option<bool>,
    /// whether the acknowledgement is maintained when the status changes
    /// to another non-OK status, leaving this unset uses the Centreon
    /// server-side default
    #[builder(default, setter(strip_option))]
    is_sticky: Option<bool>,
}

impl<'a> AddServiceAcknowledgement<'a> {
    /// Create a builder for the endpoint.
    #[must_use]
    pub fn builder() -> AddServiceAcknowledgementBuilder<'a> {
        AddServiceAcknowledgementBuilder::default()
    }
}

impl Endpoint for AddServiceAcknowledgement<'_> {
    fn method(&self) -> Method {
        Method::POST
    }

    fn endpoint(&self) -> Cow<'static, str> {
        format!(
            "monitoring/hosts/{}/services/{}/acknowledgements",
            self.host_id, self.service_id
        )
        .into()
    }

    fn body(&self) -> Result<Option<(&'static str, Vec<u8>)>, crate::Error> {
        json_body(&AcknowledgementAddBody {
            comment: &self.comment,
            is_notify_contacts: self.is_notify_contacts,
            is_persistent_comment: self.is_persistent_comment,
            is_sticky: self.is_sticky,
            with_services: None,
        })
    }
}

/// The endpoint for `GET monitoring/downtimes`, listing the downtimes of
/// both hosts and services.
///
/// This is a [Pageable] endpoint, use it with
/// `json_response_body_page`, `json_response_body_all_pages`,
/// `json_response_body_all_pages_iter` (blocking) or
/// `json_response_body_all_pages_stream` (async) and [Downtime] as the
/// result type.
///
/// The fields available to [Search] expressions and [SortBy] are: `id`,
/// `entry_time`, `is_cancelled`, `comment`, `deletion_time`, `duration`,
/// `end_time`, `is_fixed`, `start_time`, `host.id`, `host.name`,
/// `host.alias`, `host.address`, `host.display_name`, `host.state`,
/// `poller.id`, `contact.id` and `contact.name`.
///
/// ```
/// use centreon_api::api::monitoring::ListDowntimes;
/// use centreon_api::search::{Search, SortBy};
///
/// # fn main() -> Result<(), centreon_api::Error> {
/// let endpoint = ListDowntimes::builder()
///     .search(Search::equal("host.id", 14))
///     .sort_by(vec![SortBy::descending("start_time")])
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Default, Builder)]
#[builder(build_fn(error = "crate::Error"))]
pub struct ListDowntimes {
    /// only return downtimes matching this search expression
    #[builder(default, setter(strip_option))]
    search: Option<Search>,
    /// return the downtimes sorted by these criteria, in slice order of
    /// priority
    #[builder(default)]
    sort_by: Vec<SortBy>,
}

impl ListDowntimes {
    /// Create a builder for the endpoint.
    #[must_use]
    pub fn builder() -> ListDowntimesBuilder {
        ListDowntimesBuilder::default()
    }
}

impl Endpoint for ListDowntimes {
    fn method(&self) -> Method {
        Method::GET
    }

    fn endpoint(&self) -> Cow<'static, str> {
        "monitoring/downtimes".into()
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

impl ReturnsJsonResponse for ListDowntimes {}
impl Pageable for ListDowntimes {}

/// a host or service downtime as returned by [ListDowntimes], following
/// the `Downtime.Host`/`Downtime.Service` schemas of the Centreon OpenAPI
/// spec
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Downtime {
    /// the id of the downtime
    pub id: u64,
    /// the id of the host the downtime is set on
    pub host_id: u64,
    /// the id of the service the downtime is set on, null or missing for
    /// host downtimes
    #[serde(default)]
    pub service_id: Option<u64>,
    /// the id of the contact who requested the downtime
    #[serde(default)]
    pub author_id: Option<u64>,
    /// the name of the contact who requested the downtime
    #[serde(default)]
    pub author_name: Option<String>,
    /// the comment describing the downtime
    #[serde(default)]
    pub comment: Option<String>,
    /// the duration of the downtime in seconds
    #[serde(default)]
    pub duration: Option<u64>,
    /// the date the downtime was requested
    #[serde(
        default,
        deserialize_with = "crate::serde::deserialize_optional_centreon_timestamp"
    )]
    pub entry_time: Option<time::OffsetDateTime>,
    /// the scheduled start date of the downtime
    #[serde(
        default,
        deserialize_with = "crate::serde::deserialize_optional_centreon_timestamp"
    )]
    pub start_time: Option<time::OffsetDateTime>,
    /// the scheduled end date of the downtime
    #[serde(
        default,
        deserialize_with = "crate::serde::deserialize_optional_centreon_timestamp"
    )]
    pub end_time: Option<time::OffsetDateTime>,
    /// the date the cancellation of the downtime was requested, null
    /// while the downtime is active
    #[serde(
        default,
        deserialize_with = "crate::serde::deserialize_optional_centreon_timestamp"
    )]
    pub deletion_time: Option<time::OffsetDateTime>,
    /// the date the downtime actually started, null while the downtime
    /// has not started yet
    #[serde(
        default,
        deserialize_with = "crate::serde::deserialize_optional_centreon_timestamp"
    )]
    pub actual_start_time: Option<time::OffsetDateTime>,
    /// the date the downtime actually ended, null while the downtime has
    /// not ended yet
    #[serde(
        default,
        deserialize_with = "crate::serde::deserialize_optional_centreon_timestamp"
    )]
    pub actual_end_time: Option<time::OffsetDateTime>,
    /// whether the downtime has started
    #[serde(default)]
    pub is_started: Option<bool>,
    /// whether the downtime has been cancelled
    #[serde(default)]
    pub is_cancelled: Option<bool>,
    /// whether the downtime is fixed, i.e. applies exactly between its
    /// start and end date instead of for its duration starting at the
    /// first problem within that window
    #[serde(default)]
    pub is_fixed: Option<bool>,
}

/// the request body shared by [AddHostDowntime] (which additionally
/// serializes `with_services`) and [AddServiceDowntime], following the
/// `Downtime.Host.Add`/`Downtime.Service.Add` schemas of the Centreon
/// OpenAPI spec
///
/// unlike the acknowledgement body all fields except `with_services` are
/// required by the Centreon request validation, so only `with_services`
/// is left out of the body when unset to let the Centreon server-side
/// default (false) apply
#[derive(Debug, Serialize)]
struct DowntimeAddBody<'a> {
    /// the scheduled start date of the downtime
    #[serde(serialize_with = "crate::serde::serialize_centreon_timestamp")]
    start_time: time::OffsetDateTime,
    /// the scheduled end date of the downtime
    #[serde(serialize_with = "crate::serde::serialize_centreon_timestamp")]
    end_time: time::OffsetDateTime,
    /// whether the downtime is fixed
    is_fixed: bool,
    /// the duration of the downtime in seconds
    duration: u64,
    /// the comment describing the downtime
    comment: &'a str,
    /// whether to also schedule the downtime on all services of the host,
    /// only used by [AddHostDowntime]
    #[serde(skip_serializing_if = "Option::is_none")]
    with_services: Option<bool>,
}

/// The endpoint for `POST monitoring/hosts/{host_id}/downtimes`,
/// scheduling a downtime on a host.
///
/// The request returns no response body (204), use it with
/// `ignore_response_body`.
///
/// For a fixed downtime (`is_fixed(true)`) the downtime applies exactly
/// between `start_time` and `end_time`; for a flexible downtime
/// (`is_fixed(false)`) it applies for `duration` seconds starting at the
/// first host problem between `start_time` and `end_time`. Centreon
/// requires the `duration` field even for fixed downtimes, where the web
/// UI sends the difference between end and start time.
///
/// ```
/// use centreon_api::api::monitoring::AddHostDowntime;
/// use time::macros::datetime;
///
/// # fn main() -> Result<(), centreon_api::Error> {
/// let endpoint = AddHostDowntime::builder()
///     .host_id(14)
///     .start_time(datetime!(2024-01-15 22:00:00 UTC))
///     .end_time(datetime!(2024-01-16 02:00:00 UTC))
///     .is_fixed(true)
///     .duration(4 * 3600)
///     .comment("planned network maintenance")
///     .with_services(true)
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Builder)]
#[builder(build_fn(error = "crate::Error"))]
pub struct AddHostDowntime<'a> {
    /// the id of the host to schedule the downtime on
    host_id: u64,
    /// the scheduled start date of the downtime
    start_time: time::OffsetDateTime,
    /// the scheduled end date of the downtime
    end_time: time::OffsetDateTime,
    /// whether the downtime is fixed, i.e. applies exactly between its
    /// start and end date instead of for its duration starting at the
    /// first problem within that window
    is_fixed: bool,
    /// the duration of the downtime in seconds, only effective for
    /// flexible (non-fixed) downtimes but required by Centreon either way
    duration: u64,
    /// the comment describing the downtime
    #[builder(setter(into))]
    comment: Cow<'a, str>,
    /// whether to also schedule the downtime on all services of the host,
    /// leaving this unset uses the Centreon server-side default (false)
    #[builder(default, setter(strip_option))]
    with_services: Option<bool>,
}

impl<'a> AddHostDowntime<'a> {
    /// Create a builder for the endpoint.
    #[must_use]
    pub fn builder() -> AddHostDowntimeBuilder<'a> {
        AddHostDowntimeBuilder::default()
    }
}

impl Endpoint for AddHostDowntime<'_> {
    fn method(&self) -> Method {
        Method::POST
    }

    fn endpoint(&self) -> Cow<'static, str> {
        format!("monitoring/hosts/{}/downtimes", self.host_id).into()
    }

    fn body(&self) -> Result<Option<(&'static str, Vec<u8>)>, crate::Error> {
        json_body(&DowntimeAddBody {
            start_time: self.start_time,
            end_time: self.end_time,
            is_fixed: self.is_fixed,
            duration: self.duration,
            comment: &self.comment,
            with_services: self.with_services,
        })
    }
}

/// The endpoint for
/// `POST monitoring/hosts/{host_id}/services/{service_id}/downtimes`,
/// scheduling a downtime on a service.
///
/// The request returns no response body (204), use it with
/// `ignore_response_body`.
///
/// For a fixed downtime (`is_fixed(true)`) the downtime applies exactly
/// between `start_time` and `end_time`; for a flexible downtime
/// (`is_fixed(false)`) it applies for `duration` seconds starting at the
/// first service problem between `start_time` and `end_time`. Centreon
/// requires the `duration` field even for fixed downtimes, where the web
/// UI sends the difference between end and start time.
///
/// ```
/// use centreon_api::api::monitoring::AddServiceDowntime;
/// use time::macros::datetime;
///
/// # fn main() -> Result<(), centreon_api::Error> {
/// let endpoint = AddServiceDowntime::builder()
///     .host_id(14)
///     .service_id(31)
///     .start_time(datetime!(2024-01-15 22:00:00 UTC))
///     .end_time(datetime!(2024-01-16 02:00:00 UTC))
///     .is_fixed(false)
///     .duration(3600)
///     .comment("database migration")
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Builder)]
#[builder(build_fn(error = "crate::Error"))]
pub struct AddServiceDowntime<'a> {
    /// the id of the host the service to schedule the downtime on
    /// belongs to
    host_id: u64,
    /// the id of the service to schedule the downtime on
    service_id: u64,
    /// the scheduled start date of the downtime
    start_time: time::OffsetDateTime,
    /// the scheduled end date of the downtime
    end_time: time::OffsetDateTime,
    /// whether the downtime is fixed, i.e. applies exactly between its
    /// start and end date instead of for its duration starting at the
    /// first problem within that window
    is_fixed: bool,
    /// the duration of the downtime in seconds, only effective for
    /// flexible (non-fixed) downtimes but required by Centreon either way
    duration: u64,
    /// the comment describing the downtime
    #[builder(setter(into))]
    comment: Cow<'a, str>,
}

impl<'a> AddServiceDowntime<'a> {
    /// Create a builder for the endpoint.
    #[must_use]
    pub fn builder() -> AddServiceDowntimeBuilder<'a> {
        AddServiceDowntimeBuilder::default()
    }
}

impl Endpoint for AddServiceDowntime<'_> {
    fn method(&self) -> Method {
        Method::POST
    }

    fn endpoint(&self) -> Cow<'static, str> {
        format!(
            "monitoring/hosts/{}/services/{}/downtimes",
            self.host_id, self.service_id
        )
        .into()
    }

    fn body(&self) -> Result<Option<(&'static str, Vec<u8>)>, crate::Error> {
        json_body(&DowntimeAddBody {
            start_time: self.start_time,
            end_time: self.end_time,
            is_fixed: self.is_fixed,
            duration: self.duration,
            comment: &self.comment,
            with_services: None,
        })
    }
}

/// The endpoint for `DELETE monitoring/downtimes/{downtime_id}`,
/// cancelling a downtime.
///
/// The request returns no response body (204), use it with
/// `ignore_response_body`.
///
/// ```
/// use centreon_api::api::monitoring::DeleteDowntime;
///
/// # fn main() -> Result<(), centreon_api::Error> {
/// let endpoint = DeleteDowntime::builder().downtime_id(329).build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Builder)]
#[builder(build_fn(error = "crate::Error"))]
pub struct DeleteDowntime {
    /// the id of the downtime to cancel
    downtime_id: u64,
}

impl DeleteDowntime {
    /// Create a builder for the endpoint.
    #[must_use]
    pub fn builder() -> DeleteDowntimeBuilder {
        DeleteDowntimeBuilder::default()
    }
}

impl Endpoint for DeleteDowntime {
    fn method(&self) -> Method {
        Method::DELETE
    }

    fn endpoint(&self) -> Cow<'static, str> {
        format!("monitoring/downtimes/{}", self.downtime_id).into()
    }
}

#[cfg(test)]
mod test {
    use super::{
        Acknowledgement, AddHostAcknowledgement, AddHostDowntime, AddServiceAcknowledgement,
        AddServiceDowntime, DeleteDowntime, Downtime, ListAcknowledgements, ListDowntimes,
        ListResources, Resource, ResourceIcon, ResourceLinks, ResourceLinksEndpoints,
        ResourceLinksExternals, ResourceLinksUris, ResourceParent, ResourceSeverity, ResourceState,
        ResourceStatus, ResourceStatusName, ResourceType, StatusType,
    };
    use crate::api::Endpoint as _;
    use crate::search::{Search, SortBy};
    use pretty_assertions::assert_eq;
    use reqwest::Method;
    use std::error::Error;
    use time::macros::datetime;

    #[test]
    fn test_list_resources_endpoint_defaults() -> Result<(), Box<dyn Error>> {
        let endpoint = ListResources::builder().build()?;
        assert_eq!(endpoint.method(), Method::GET);
        assert_eq!(endpoint.endpoint(), "monitoring/resources");
        assert!(
            endpoint.body()?.is_none(),
            "list resources should not have a request body"
        );
        let mut url = url::Url::parse("https://example.com/centreon/api/latest/")?;
        url = url.join(&endpoint.endpoint())?;
        endpoint.parameters().add_to_url(&mut url);
        assert_eq!(
            url.as_str(),
            "https://example.com/centreon/api/latest/monitoring/resources",
            "an unfiltered listing should not have any query parameters"
        );
        Ok(())
    }

    #[test]
    fn test_list_resources_parameters() -> Result<(), Box<dyn Error>> {
        let endpoint = ListResources::builder()
            .types(vec![ResourceType::Host, ResourceType::Service])
            .states(vec![ResourceState::UnhandledProblems])
            .statuses(vec![ResourceStatusName::Critical, ResourceStatusName::Down])
            .status_types(vec![StatusType::Hard])
            .hostgroup_names(vec!["ESX-Paris".to_string(), "ESX-London".to_string()])
            .servicegroup_names(vec!["Ping-Services".to_string()])
            .host_category_names(vec!["Linux".to_string()])
            .service_category_names(vec!["CPUs".to_string()])
            .host_severity_names(vec!["Critical-Hosts".to_string()])
            .service_severity_names(vec!["Priority 1".to_string()])
            .host_severity_levels(vec![50, 75])
            .service_severity_levels(vec![1])
            .monitoring_server_names(vec!["Central".to_string()])
            .search(Search::like("h.name", "%web%"))
            .sort_by(vec![
                SortBy::descending("status"),
                SortBy::ascending("name"),
            ])
            .build()?;
        let mut url =
            url::Url::parse("https://example.com/centreon/api/latest/monitoring/resources")?;
        endpoint.parameters().add_to_url(&mut url);
        let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        assert_eq!(
            pairs,
            vec![
                ("types".to_string(), r#"["host","service"]"#.to_string()),
                (
                    "states".to_string(),
                    r#"["unhandled_problems"]"#.to_string()
                ),
                ("statuses".to_string(), r#"["CRITICAL","DOWN"]"#.to_string()),
                ("status_types".to_string(), r#"["hard"]"#.to_string()),
                (
                    "hostgroup_names".to_string(),
                    r#"["ESX-Paris","ESX-London"]"#.to_string()
                ),
                (
                    "servicegroup_names".to_string(),
                    r#"["Ping-Services"]"#.to_string()
                ),
                (
                    "host_category_names".to_string(),
                    r#"["Linux"]"#.to_string()
                ),
                (
                    "service_category_names".to_string(),
                    r#"["CPUs"]"#.to_string()
                ),
                (
                    "host_severity_names".to_string(),
                    r#"["Critical-Hosts"]"#.to_string()
                ),
                (
                    "service_severity_names".to_string(),
                    r#"["Priority 1"]"#.to_string()
                ),
                ("host_severity_levels".to_string(), "[50,75]".to_string()),
                ("service_severity_levels".to_string(), "[1]".to_string()),
                (
                    "monitoring_server_names".to_string(),
                    r#"["Central"]"#.to_string()
                ),
                (
                    "search".to_string(),
                    r#"{"h.name":{"$lk":"%web%"}}"#.to_string()
                ),
                (
                    "sort_by".to_string(),
                    r#"{"status":"DESC","name":"ASC"}"#.to_string()
                ),
            ]
        );
        Ok(())
    }

    #[test]
    fn test_serialize_anomaly_detection_type() -> Result<(), Box<dyn Error>> {
        assert_eq!(
            serde_json::to_string(&vec![ResourceType::AnomalyDetection])?,
            r#"["anomaly-detection"]"#,
        );
        Ok(())
    }

    /// a service resource based on the field examples of the
    /// `Monitoring.ResourceMain` schema in the Centreon OpenAPI spec
    /// (`centreon/doc/API/centreon-api.yaml`)
    #[test]
    fn test_parse_service_resource() -> Result<(), Box<dyn Error>> {
        let parsed: Resource = serde_json::from_str(
            r#"
            {
                "uuid": "h14-s31",
                "type": "service",
                "short_type": "s",
                "id": 31,
                "host_id": 14,
                "service_id": 31,
                "name": "Ping",
                "alias": null,
                "fqdn": null,
                "links": {
                    "uris": {
                        "configuration": "/centreon/main.php?p=60201&o=c&service_id=31",
                        "logs": null,
                        "reporting": null
                    },
                    "endpoints": {
                        "details": "/centreon/api/latest/monitoring/resources/hosts/14/services/31",
                        "timeline": "/centreon/api/latest/monitoring/hosts/14/services/31/timeline",
                        "status_graph": null,
                        "performance_graph": null,
                        "acknowledgement": "/centreon/api/latest/monitoring/hosts/14/services/31/acknowledgements?limit=1",
                        "downtime": "/centreon/api/latest/monitoring/hosts/14/services/31/downtimes",
                        "notification_policy": null,
                        "check": "/centreon/api/latest/monitoring/hosts/14/services/31/check"
                    },
                    "externals": {
                        "action_url": null,
                        "notes": {
                            "label": "Documentation",
                            "url": "https://wiki.example.com/ping"
                        }
                    }
                },
                "monitoring_server_name": "Central",
                "icon": null,
                "parent": {
                    "uuid": "h14",
                    "type": "host",
                    "short_type": "h",
                    "id": 14,
                    "name": "Centreon-Central",
                    "alias": "Centreon-Central",
                    "fqdn": "127.0.0.1",
                    "status": {
                        "code": 0,
                        "name": "UP",
                        "severity_code": 5
                    }
                },
                "status": {
                    "code": 2,
                    "name": "CRITICAL",
                    "severity_code": 1
                },
                "is_in_downtime": false,
                "is_acknowledged": false,
                "duration": "2h 3m",
                "last_status_change": "2024-01-15T09:30:00Z",
                "last_time_with_no_issue": null,
                "tries": "3/3 (H)",
                "last_check": "1m 26s",
                "information": "CRITICAL - 127.0.0.1: rta nan, lost 100%",
                "has_active_checks_enabled": true,
                "has_passive_checks_enabled": false,
                "performance_data": null,
                "is_notification_enabled": false,
                "severity": {
                    "type": "service",
                    "id": 1,
                    "name": "Priority 1",
                    "level": 1,
                    "icon": {
                        "id": 1,
                        "name": "severity-1",
                        "url": "/centreon/img/media/severity-1.png"
                    }
                }
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            Resource {
                uuid: "h14-s31".to_string(),
                resource_type: ResourceType::Service,
                short_type: Some("s".to_string()),
                id: 31,
                host_id: Some(14),
                service_id: Some(31),
                name: "Ping".to_string(),
                alias: None,
                fqdn: None,
                links: Some(ResourceLinks {
                    uris: Some(ResourceLinksUris {
                        configuration: Some(
                            "/centreon/main.php?p=60201&o=c&service_id=31".to_string()
                        ),
                        logs: None,
                        reporting: None,
                    }),
                    endpoints: Some(ResourceLinksEndpoints {
                        details: Some(
                            "/centreon/api/latest/monitoring/resources/hosts/14/services/31"
                                .to_string()
                        ),
                        timeline: Some(
                            "/centreon/api/latest/monitoring/hosts/14/services/31/timeline"
                                .to_string()
                        ),
                        status_graph: None,
                        performance_graph: None,
                        acknowledgement: Some(
                            "/centreon/api/latest/monitoring/hosts/14/services/31/acknowledgements?limit=1"
                                .to_string()
                        ),
                        downtime: Some(
                            "/centreon/api/latest/monitoring/hosts/14/services/31/downtimes"
                                .to_string()
                        ),
                        notification_policy: None,
                        check: Some(
                            "/centreon/api/latest/monitoring/hosts/14/services/31/check"
                                .to_string()
                        ),
                    }),
                    externals: Some(ResourceLinksExternals {
                        action_url: None,
                        notes: Some(super::ResourceNotes {
                            label: Some("Documentation".to_string()),
                            url: Some("https://wiki.example.com/ping".to_string()),
                        }),
                    }),
                }),
                monitoring_server_name: Some("Central".to_string()),
                icon: None,
                parent: Some(ResourceParent {
                    uuid: Some("h14".to_string()),
                    resource_type: ResourceType::Host,
                    short_type: Some("h".to_string()),
                    id: 14,
                    name: "Centreon-Central".to_string(),
                    alias: Some("Centreon-Central".to_string()),
                    fqdn: Some("127.0.0.1".to_string()),
                    links: None,
                    status: Some(ResourceStatus {
                        code: 0,
                        name: ResourceStatusName::Up,
                        severity_code: 5,
                    }),
                }),
                status: Some(ResourceStatus {
                    code: 2,
                    name: ResourceStatusName::Critical,
                    severity_code: 1,
                }),
                is_in_downtime: false,
                is_acknowledged: false,
                duration: Some("2h 3m".to_string()),
                last_status_change: Some(datetime!(2024-01-15 09:30:00 UTC)),
                last_time_with_no_issue: None,
                tries: Some("3/3 (H)".to_string()),
                last_check: Some("1m 26s".to_string()),
                information: Some("CRITICAL - 127.0.0.1: rta nan, lost 100%".to_string()),
                has_active_checks_enabled: Some(true),
                has_passive_checks_enabled: Some(false),
                performance_data: None,
                is_notification_enabled: Some(false),
                severity: Some(ResourceSeverity {
                    id: 1,
                    name: "Priority 1".to_string(),
                    severity_type: Some("service".to_string()),
                    level: Some(1),
                    icon: Some(ResourceIcon {
                        id: Some(1),
                        name: Some("severity-1".to_string()),
                        url: Some("/centreon/img/media/severity-1.png".to_string()),
                    }),
                }),
            }
        );
        Ok(())
    }

    /// a host resource with only the always-present fields, checking that
    /// all the optional fields default correctly when their keys are
    /// missing entirely
    #[test]
    fn test_parse_minimal_host_resource() -> Result<(), Box<dyn Error>> {
        let parsed: Resource = serde_json::from_str(
            r#"
            {
                "uuid": "h14",
                "type": "host",
                "id": 14,
                "host_id": 14,
                "service_id": null,
                "name": "Centreon-Central",
                "status": {
                    "code": 0,
                    "name": "UP",
                    "severity_code": 5
                }
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            Resource {
                uuid: "h14".to_string(),
                resource_type: ResourceType::Host,
                short_type: None,
                id: 14,
                host_id: Some(14),
                service_id: None,
                name: "Centreon-Central".to_string(),
                alias: None,
                fqdn: None,
                links: None,
                monitoring_server_name: None,
                icon: None,
                parent: None,
                status: Some(ResourceStatus {
                    code: 0,
                    name: ResourceStatusName::Up,
                    severity_code: 5,
                }),
                is_in_downtime: false,
                is_acknowledged: false,
                duration: None,
                last_status_change: None,
                last_time_with_no_issue: None,
                tries: None,
                last_check: None,
                information: None,
                has_active_checks_enabled: None,
                has_passive_checks_enabled: None,
                performance_data: None,
                is_notification_enabled: None,
                severity: None,
            }
        );
        Ok(())
    }

    #[test]
    fn test_list_acknowledgements_endpoint_defaults() -> Result<(), Box<dyn Error>> {
        let endpoint = ListAcknowledgements::builder().build()?;
        assert_eq!(endpoint.method(), Method::GET);
        assert_eq!(endpoint.endpoint(), "monitoring/acknowledgements");
        assert!(
            endpoint.body()?.is_none(),
            "list acknowledgements should not have a request body"
        );
        let mut url = url::Url::parse("https://example.com/centreon/api/latest/")?;
        url = url.join(&endpoint.endpoint())?;
        endpoint.parameters().add_to_url(&mut url);
        assert_eq!(
            url.as_str(),
            "https://example.com/centreon/api/latest/monitoring/acknowledgements",
            "an unfiltered listing should not have any query parameters"
        );
        Ok(())
    }

    #[test]
    fn test_list_acknowledgements_parameters() -> Result<(), Box<dyn Error>> {
        let endpoint = ListAcknowledgements::builder()
            .search(Search::equal("host_id", 14))
            .sort_by(vec![SortBy::descending("entry_time")])
            .build()?;
        let mut url =
            url::Url::parse("https://example.com/centreon/api/latest/monitoring/acknowledgements")?;
        endpoint.parameters().add_to_url(&mut url);
        let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        assert_eq!(
            pairs,
            vec![
                (
                    "search".to_string(),
                    r#"{"host_id":{"$eq":14}}"#.to_string()
                ),
                (
                    "sort_by".to_string(),
                    r#"{"entry_time":"DESC"}"#.to_string()
                ),
            ]
        );
        Ok(())
    }

    #[test]
    fn test_add_host_acknowledgement_endpoint() -> Result<(), Box<dyn Error>> {
        let endpoint = AddHostAcknowledgement::builder()
            .host_id(14)
            .comment("Acknowledged by admin")
            .is_notify_contacts(false)
            .is_persistent_comment(true)
            .is_sticky(true)
            .with_services(true)
            .build()?;
        assert_eq!(endpoint.method(), Method::POST);
        assert_eq!(endpoint.endpoint(), "monitoring/hosts/14/acknowledgements");
        let (mime, data) = endpoint.body()?.ok_or("expected a request body")?;
        assert_eq!(mime, "application/json");
        let parsed: serde_json::Value = serde_json::from_slice(&data)?;
        assert_eq!(
            parsed,
            serde_json::json!({
                "comment": "Acknowledged by admin",
                "is_notify_contacts": false,
                "is_persistent_comment": true,
                "is_sticky": true,
                "with_services": true
            })
        );
        Ok(())
    }

    #[test]
    fn test_add_host_acknowledgement_minimal_body() -> Result<(), Box<dyn Error>> {
        let endpoint = AddHostAcknowledgement::builder()
            .host_id(14)
            .comment("Acknowledged by admin")
            .build()?;
        let (_, data) = endpoint.body()?.ok_or("expected a request body")?;
        let parsed: serde_json::Value = serde_json::from_slice(&data)?;
        assert_eq!(
            parsed,
            serde_json::json!({
                "comment": "Acknowledged by admin"
            }),
            "unset flags should be left out of the body so the Centreon server-side defaults apply"
        );
        Ok(())
    }

    #[test]
    fn test_add_host_acknowledgement_builder_missing_field_fails() {
        let result = AddHostAcknowledgement::builder().host_id(14).build();
        assert!(
            matches!(result, Err(crate::Error::UninitializedFieldInBuilder(_))),
            "building a host acknowledgement without a comment should fail"
        );
    }

    #[test]
    fn test_add_service_acknowledgement_endpoint() -> Result<(), Box<dyn Error>> {
        let endpoint = AddServiceAcknowledgement::builder()
            .host_id(14)
            .service_id(31)
            .comment("Acknowledged by admin")
            .is_sticky(false)
            .build()?;
        assert_eq!(endpoint.method(), Method::POST);
        assert_eq!(
            endpoint.endpoint(),
            "monitoring/hosts/14/services/31/acknowledgements"
        );
        let (mime, data) = endpoint.body()?.ok_or("expected a request body")?;
        assert_eq!(mime, "application/json");
        let parsed: serde_json::Value = serde_json::from_slice(&data)?;
        assert_eq!(
            parsed,
            serde_json::json!({
                "comment": "Acknowledged by admin",
                "is_sticky": false
            })
        );
        Ok(())
    }

    /// a service acknowledgement based on the field examples of the
    /// `Acknowledgement.Host`/`Acknowledgement.Service` schemas in the
    /// Centreon OpenAPI spec (`centreon/doc/API/centreon-api.yaml`)
    #[test]
    fn test_parse_service_acknowledgement() -> Result<(), Box<dyn Error>> {
        let parsed: Acknowledgement = serde_json::from_str(
            r#"
            {
                "id": 34,
                "author_id": 3,
                "author_name": "admin",
                "comment": "Acknowledged by admin",
                "deletion_time": null,
                "entry_time": "2024-01-15T09:30:00Z",
                "host_id": 12,
                "service_id": 5,
                "poller_id": 1,
                "is_notify_contacts": false,
                "is_persistent_comment": true,
                "is_sticky": true,
                "state": 1
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            Acknowledgement {
                id: 34,
                host_id: 12,
                service_id: Some(5),
                poller_id: Some(1),
                author_id: Some(3),
                author_name: Some("admin".to_string()),
                comment: Some("Acknowledged by admin".to_string()),
                entry_time: Some(datetime!(2024-01-15 09:30:00 UTC)),
                deletion_time: None,
                is_notify_contacts: Some(false),
                is_persistent_comment: Some(true),
                is_sticky: Some(true),
                state: Some(1),
            }
        );
        Ok(())
    }

    /// a host acknowledgement with only the always-present fields, checking
    /// that all the optional fields default correctly when their keys are
    /// missing entirely
    #[test]
    fn test_parse_minimal_host_acknowledgement() -> Result<(), Box<dyn Error>> {
        let parsed: Acknowledgement = serde_json::from_str(
            r#"
            {
                "id": 34,
                "host_id": 12
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            Acknowledgement {
                id: 34,
                host_id: 12,
                service_id: None,
                poller_id: None,
                author_id: None,
                author_name: None,
                comment: None,
                entry_time: None,
                deletion_time: None,
                is_notify_contacts: None,
                is_persistent_comment: None,
                is_sticky: None,
                state: None,
            }
        );
        Ok(())
    }

    #[test]
    fn test_list_downtimes_endpoint_defaults() -> Result<(), Box<dyn Error>> {
        let endpoint = ListDowntimes::builder().build()?;
        assert_eq!(endpoint.method(), Method::GET);
        assert_eq!(endpoint.endpoint(), "monitoring/downtimes");
        assert!(
            endpoint.body()?.is_none(),
            "list downtimes should not have a request body"
        );
        let mut url = url::Url::parse("https://example.com/centreon/api/latest/")?;
        url = url.join(&endpoint.endpoint())?;
        endpoint.parameters().add_to_url(&mut url);
        assert_eq!(
            url.as_str(),
            "https://example.com/centreon/api/latest/monitoring/downtimes",
            "an unfiltered listing should not have any query parameters"
        );
        Ok(())
    }

    #[test]
    fn test_list_downtimes_parameters() -> Result<(), Box<dyn Error>> {
        let endpoint = ListDowntimes::builder()
            .search(Search::equal("host.id", 14))
            .sort_by(vec![SortBy::descending("start_time")])
            .build()?;
        let mut url =
            url::Url::parse("https://example.com/centreon/api/latest/monitoring/downtimes")?;
        endpoint.parameters().add_to_url(&mut url);
        let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        assert_eq!(
            pairs,
            vec![
                (
                    "search".to_string(),
                    r#"{"host.id":{"$eq":14}}"#.to_string()
                ),
                (
                    "sort_by".to_string(),
                    r#"{"start_time":"DESC"}"#.to_string()
                ),
            ]
        );
        Ok(())
    }

    #[test]
    fn test_add_host_downtime_endpoint() -> Result<(), Box<dyn Error>> {
        let endpoint = AddHostDowntime::builder()
            .host_id(14)
            .start_time(datetime!(2024-01-15 22:00:00 UTC))
            .end_time(datetime!(2024-01-16 02:00:00 UTC))
            .is_fixed(true)
            .duration(4 * 3600)
            .comment("Downtime set by admin")
            .with_services(true)
            .build()?;
        assert_eq!(endpoint.method(), Method::POST);
        assert_eq!(endpoint.endpoint(), "monitoring/hosts/14/downtimes");
        let (mime, data) = endpoint.body()?.ok_or("expected a request body")?;
        assert_eq!(mime, "application/json");
        let parsed: serde_json::Value = serde_json::from_slice(&data)?;
        assert_eq!(
            parsed,
            serde_json::json!({
                "start_time": "2024-01-15T22:00:00Z",
                "end_time": "2024-01-16T02:00:00Z",
                "is_fixed": true,
                "duration": 14400,
                "comment": "Downtime set by admin",
                "with_services": true
            })
        );
        Ok(())
    }

    #[test]
    fn test_add_host_downtime_without_with_services() -> Result<(), Box<dyn Error>> {
        let endpoint = AddHostDowntime::builder()
            .host_id(14)
            .start_time(datetime!(2024-01-15 22:00:00 UTC))
            .end_time(datetime!(2024-01-16 02:00:00 UTC))
            .is_fixed(true)
            .duration(4 * 3600)
            .comment("Downtime set by admin")
            .build()?;
        let (_, data) = endpoint.body()?.ok_or("expected a request body")?;
        let parsed: serde_json::Value = serde_json::from_slice(&data)?;
        assert_eq!(
            parsed,
            serde_json::json!({
                "start_time": "2024-01-15T22:00:00Z",
                "end_time": "2024-01-16T02:00:00Z",
                "is_fixed": true,
                "duration": 14400,
                "comment": "Downtime set by admin"
            }),
            "an unset with_services flag should be left out of the body so the Centreon server-side default applies"
        );
        Ok(())
    }

    #[test]
    fn test_add_host_downtime_builder_missing_field_fails() {
        let result = AddHostDowntime::builder()
            .host_id(14)
            .comment("Downtime set by admin")
            .build();
        assert!(
            matches!(result, Err(crate::Error::UninitializedFieldInBuilder(_))),
            "building a host downtime without the required time fields should fail"
        );
    }

    #[test]
    fn test_add_service_downtime_endpoint() -> Result<(), Box<dyn Error>> {
        let endpoint = AddServiceDowntime::builder()
            .host_id(14)
            .service_id(31)
            .start_time(datetime!(2024-01-15 22:00:00 UTC))
            .end_time(datetime!(2024-01-16 02:00:00 UTC))
            .is_fixed(false)
            .duration(3600)
            .comment("Downtime set by admin")
            .build()?;
        assert_eq!(endpoint.method(), Method::POST);
        assert_eq!(
            endpoint.endpoint(),
            "monitoring/hosts/14/services/31/downtimes"
        );
        let (mime, data) = endpoint.body()?.ok_or("expected a request body")?;
        assert_eq!(mime, "application/json");
        let parsed: serde_json::Value = serde_json::from_slice(&data)?;
        assert_eq!(
            parsed,
            serde_json::json!({
                "start_time": "2024-01-15T22:00:00Z",
                "end_time": "2024-01-16T02:00:00Z",
                "is_fixed": false,
                "duration": 3600,
                "comment": "Downtime set by admin"
            })
        );
        Ok(())
    }

    #[test]
    fn test_delete_downtime_endpoint() -> Result<(), Box<dyn Error>> {
        let endpoint = DeleteDowntime::builder().downtime_id(329).build()?;
        assert_eq!(endpoint.method(), Method::DELETE);
        assert_eq!(endpoint.endpoint(), "monitoring/downtimes/329");
        assert!(
            endpoint.body()?.is_none(),
            "deleting a downtime should not have a request body"
        );
        let mut url = url::Url::parse("https://example.com/centreon/api/latest/")?;
        url = url.join(&endpoint.endpoint())?;
        endpoint.parameters().add_to_url(&mut url);
        assert_eq!(
            url.as_str(),
            "https://example.com/centreon/api/latest/monitoring/downtimes/329",
            "deleting a downtime should not have any query parameters"
        );
        Ok(())
    }

    /// a service downtime based on the field examples of the
    /// `Downtime.Host`/`Downtime.Service` schemas in the Centreon OpenAPI
    /// spec (`centreon/doc/API/centreon-api.yaml`)
    #[test]
    fn test_parse_service_downtime() -> Result<(), Box<dyn Error>> {
        let parsed: Downtime = serde_json::from_str(
            r#"
            {
                "id": 329,
                "author_id": 3,
                "author_name": "admin",
                "host_id": 12,
                "service_id": 5,
                "comment": "Downtime set by admin",
                "duration": 7200,
                "entry_time": "2024-01-15T09:30:00Z",
                "start_time": "2024-01-15T22:00:00Z",
                "end_time": "2024-01-16T00:00:00Z",
                "deletion_time": null,
                "actual_start_time": "2024-01-15T22:00:00Z",
                "actual_end_time": null,
                "is_started": true,
                "is_cancelled": false,
                "is_fixed": true
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            Downtime {
                id: 329,
                host_id: 12,
                service_id: Some(5),
                author_id: Some(3),
                author_name: Some("admin".to_string()),
                comment: Some("Downtime set by admin".to_string()),
                duration: Some(7200),
                entry_time: Some(datetime!(2024-01-15 09:30:00 UTC)),
                start_time: Some(datetime!(2024-01-15 22:00:00 UTC)),
                end_time: Some(datetime!(2024-01-16 00:00:00 UTC)),
                deletion_time: None,
                actual_start_time: Some(datetime!(2024-01-15 22:00:00 UTC)),
                actual_end_time: None,
                is_started: Some(true),
                is_cancelled: Some(false),
                is_fixed: Some(true),
            }
        );
        Ok(())
    }

    /// a host downtime with only the always-present fields, checking that
    /// all the optional fields default correctly when their keys are
    /// missing entirely
    #[test]
    fn test_parse_minimal_host_downtime() -> Result<(), Box<dyn Error>> {
        let parsed: Downtime = serde_json::from_str(
            r#"
            {
                "id": 329,
                "host_id": 12
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            Downtime {
                id: 329,
                host_id: 12,
                service_id: None,
                author_id: None,
                author_name: None,
                comment: None,
                duration: None,
                entry_time: None,
                start_time: None,
                end_time: None,
                deletion_time: None,
                actual_start_time: None,
                actual_end_time: None,
                is_started: None,
                is_cancelled: None,
                is_fixed: None,
            }
        );
        Ok(())
    }
}
