//! Offline fixture tests deserializing canned JSON response bodies through
//! the real response parsing code paths.
//!
//! The fixtures in `tests/fixtures/*.json` are generated from the example
//! values in the Centreon OpenAPI spec (`centreon/doc/API/centreon-api.yaml`
//! in the github.com/centreon/centreon repository) by
//! `tests/fixtures/generate_fixtures.py`; see that script for how to
//! regenerate them against a newer spec version.

use crate::api::auth::{LoginResponse, LogoutResponse};
use crate::api::configuration::{Host, HostGroup, Service, ServiceGroup};
use crate::api::monitoring::{
    Acknowledgement, Downtime, Resource, ResourceStatusName, ResourceType,
};
use crate::api::platform::VersionsResponse;
use crate::api::{ResponsePage, parse_json_response_body, parse_pageable_response_body};
use pretty_assertions::assert_eq;
use std::error::Error;
use time::macros::datetime;

/// parse a pageable listing fixture through the production
/// `{"result": [...], "meta": {...}}` wrapper parsing and check the
/// pagination values all fixtures share
fn parse_listing_fixture<R>(fixture: &[u8]) -> Result<Vec<R>, Box<dyn Error>>
where
    R: serde::de::DeserializeOwned + std::fmt::Debug,
{
    let page: ResponsePage<R> = parse_pageable_response_body(reqwest::StatusCode::OK, fixture)?;
    assert_eq!(page.page, 1, "spec example meta should be on page 1");
    assert_eq!(page.limit, 10, "spec example meta should have limit 10");
    assert_eq!(page.total, 1, "spec example meta should have total 1");
    Ok(page.values)
}

#[test]
fn test_login_fixture() -> Result<(), Box<dyn Error>> {
    let parsed: LoginResponse =
        parse_json_response_body(include_bytes!("../tests/fixtures/login.json"))?;
    assert_eq!(parsed.contact.alias, "admin");
    assert_eq!(parsed.security.token, "9ed937d3911d212eae59300ac6977352");
    Ok(())
}

#[test]
fn test_logout_fixture() -> Result<(), Box<dyn Error>> {
    let parsed: LogoutResponse =
        parse_json_response_body(include_bytes!("../tests/fixtures/logout.json"))?;
    assert_eq!(parsed.message, "Successful logout");
    Ok(())
}

#[test]
fn test_platform_versions_fixture() -> Result<(), Box<dyn Error>> {
    let parsed: VersionsResponse =
        parse_json_response_body(include_bytes!("../tests/fixtures/platform_versions.json"))?;
    assert_eq!(parsed.web.version, "22.04.0");
    assert_eq!(parsed.web.major, "22");
    assert!(
        parsed.modules.is_empty(),
        "the spec example has no module versions"
    );
    Ok(())
}

#[test]
fn test_monitoring_resources_fixture() -> Result<(), Box<dyn Error>> {
    let values: Vec<Resource> = parse_listing_fixture(include_bytes!(
        "../tests/fixtures/monitoring_resources.json"
    ))?;
    let resource = values.first().ok_or("expected one resource")?;
    assert_eq!(resource.uuid, "h13-s21");
    assert_eq!(resource.resource_type, ResourceType::Service);
    assert_eq!(resource.name, "Ping");
    assert_eq!(
        resource.last_status_change,
        Some(datetime!(2023-01-06 12:00:00 +01:00:00))
    );
    let parent = resource.parent.as_ref().ok_or("expected a parent")?;
    assert_eq!(parent.resource_type, ResourceType::Host);
    let status = resource.status.as_ref().ok_or("expected a status")?;
    assert_eq!(status.name, ResourceStatusName::Up);
    let severity = resource.severity.as_ref().ok_or("expected a severity")?;
    assert_eq!(severity.name, "Priority 1");
    Ok(())
}

#[test]
fn test_monitoring_acknowledgements_fixture() -> Result<(), Box<dyn Error>> {
    let values: Vec<Acknowledgement> = parse_listing_fixture(include_bytes!(
        "../tests/fixtures/monitoring_acknowledgements.json"
    ))?;
    let acknowledgement = values.first().ok_or("expected one acknowledgement")?;
    assert_eq!(acknowledgement.id, 34);
    assert_eq!(acknowledgement.host_id, 12);
    assert_eq!(acknowledgement.service_id, Some(5));
    assert_eq!(
        acknowledgement.entry_time,
        Some(datetime!(2023-01-06 12:00:00 +01:00:00))
    );
    Ok(())
}

#[test]
fn test_monitoring_downtimes_fixture() -> Result<(), Box<dyn Error>> {
    let values: Vec<Downtime> = parse_listing_fixture(include_bytes!(
        "../tests/fixtures/monitoring_downtimes.json"
    ))?;
    let downtime = values.first().ok_or("expected one downtime")?;
    assert_eq!(downtime.id, 329);
    assert_eq!(downtime.host_id, 12);
    assert_eq!(
        downtime.start_time,
        Some(datetime!(2023-01-06 12:00:00 +01:00:00))
    );
    assert_eq!(downtime.actual_end_time, None);
    Ok(())
}

#[test]
fn test_configuration_hosts_fixture() -> Result<(), Box<dyn Error>> {
    let values: Vec<Host> =
        parse_listing_fixture(include_bytes!("../tests/fixtures/configuration_hosts.json"))?;
    let host = values.first().ok_or("expected one host")?;
    assert_eq!(host.id, 1);
    assert_eq!(host.name, "Centreon-Server");
    assert_eq!(host.address, "127.0.0.1");
    assert_eq!(host.monitoring_server.name, "Central");
    assert_eq!(
        host.templates.first().map(|t| t.name.as_str()),
        Some("generic-host")
    );
    Ok(())
}

#[test]
fn test_configuration_host_groups_fixture() -> Result<(), Box<dyn Error>> {
    let values: Vec<HostGroup> = parse_listing_fixture(include_bytes!(
        "../tests/fixtures/configuration_host_groups.json"
    ))?;
    let group = values.first().ok_or("expected one host group")?;
    assert_eq!(group.id, 1);
    assert_eq!(group.name, "MySQL-Servers");
    assert_eq!(group.alias.as_deref(), Some("All MySQL Servers"));
    Ok(())
}

#[test]
fn test_configuration_service_groups_fixture() -> Result<(), Box<dyn Error>> {
    let values: Vec<ServiceGroup> = parse_listing_fixture(include_bytes!(
        "../tests/fixtures/configuration_service_groups.json"
    ))?;
    let group = values.first().ok_or("expected one service group")?;
    assert_eq!(group.id, 1);
    assert_eq!(group.name, "MySQL-Servers");
    Ok(())
}

#[test]
fn test_configuration_services_fixture() -> Result<(), Box<dyn Error>> {
    let values: Vec<Service> = parse_listing_fixture(include_bytes!(
        "../tests/fixtures/configuration_services.json"
    ))?;
    let service = values.first().ok_or("expected one service")?;
    assert_eq!(service.id, 1);
    assert_eq!(service.name, "generic-service");
    assert_eq!(
        service.groups.first().map(|g| g.name.as_str()),
        Some("sg-name")
    );
    Ok(())
}
