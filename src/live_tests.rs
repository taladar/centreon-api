//! Live integration tests exercising the real request/auth/parse code paths
//! against a running Centreon instance.
//!
//! Every test here is marked `#[ignore]` so the default `cargo test` run
//! passes without an instance; run them explicitly with
//!
//! ```sh
//! cargo test -- --ignored
//! ```
//!
//! against the disposable podman instance from `containers/centreon/` (see its
//! `README.md`). Never point them at a production Centreon: the listing tests
//! are read-only, but `up.sh` exists precisely so tests have a throwaway
//! target instead of a real system.
//!
//! Each test loads a [`CentreonInstance`](crate::config::CentreonInstance)
//! config from the TOML file named by the `CENTREON_TEST_INSTANCE_CONFIG`
//! environment variable, which `up.sh` writes and points you at. The variable
//! is optionally sourced from a `.env` file in the crate root (see
//! `.env.example`) via [`dotenvy`]. Every endpoint is covered by a blocking
//! and an async test so both client flavours stay exercised.
//!
//! When that variable is not set the tests skip (return `Ok`) instead of
//! failing, so a suite run with `--include-ignored` (as the pre-commit hook
//! and CI do) still passes on a machine without a configured instance.

use std::error::Error;
use std::path::PathBuf;

use tracing_test::traced_test;

use crate::api::configuration::{
    Host, HostGroup, ListHostGroups, ListHosts, ListServiceGroups, ListServices, Service,
    ServiceGroup,
};
use crate::api::monitoring::{
    Acknowledgement, Downtime, ListAcknowledgements, ListDowntimes, ListResources, Resource,
};
use crate::api::platform::{Versions, VersionsResponse};
use crate::api::{Centreon, CentreonAsync};

/// the environment variable the live tests read the instance config path from
const CONFIG_ENV_VAR: &str = "CENTREON_TEST_INSTANCE_CONFIG";

/// load the crate-root `.env` file if present so `CENTREON_TEST_INSTANCE_CONFIG`
/// can be set there instead of exported, ignoring a missing file but
/// propagating any real I/O or parse error
fn load_dotenv() -> Result<(), Box<dyn Error>> {
    if let Err(e) = dotenvy::dotenv()
        && !e.not_found()
    {
        return Err(e.into());
    }
    Ok(())
}

/// resolve the path to the instance config TOML from the environment,
/// sourcing an optional `.env` file first
///
/// returns [None] when the variable is not set at all, the signal used by the
/// helpers below to skip the test: these tests are `#[ignore]`d so a plain
/// `cargo test` never runs them, but a suite invoked with `--include-ignored`
/// (as the pre-commit hook and CI do) still would, and without a configured
/// instance they can only be skipped, not run
fn instance_config_path() -> Result<Option<PathBuf>, Box<dyn Error>> {
    load_dotenv()?;
    match std::env::var(CONFIG_ENV_VAR) {
        Ok(path) => Ok(Some(PathBuf::from(path))),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// build a blocking client pointed at the configured test instance, or [None]
/// (logging why) when no instance is configured so the caller can skip
fn blocking_client() -> Result<Option<Centreon>, Box<dyn Error>> {
    let Some(path) = instance_config_path()? else {
        tracing::warn!("{CONFIG_ENV_VAR} not set, skipping live test");
        return Ok(None);
    };
    Ok(Some(Centreon::from_config_file(&path)?))
}

/// build an async client pointed at the configured test instance, or [None]
/// (logging why) when no instance is configured so the caller can skip
fn async_client() -> Result<Option<CentreonAsync>, Box<dyn Error>> {
    let Some(path) = instance_config_path()? else {
        tracing::warn!("{CONFIG_ENV_VAR} not set, skipping live test");
        return Ok(None);
    };
    Ok(Some(CentreonAsync::from_config_file(&path)?))
}

#[traced_test]
#[test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
fn test_login_logout_live() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = blocking_client()? else {
        return Ok(());
    };
    centreon.login()?;
    centreon.logout()?;
    Ok(())
}

#[traced_test]
#[tokio::test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
async fn test_login_logout_live_async() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = async_client()? else {
        return Ok(());
    };
    centreon.login().await?;
    centreon.logout().await?;
    Ok(())
}

#[traced_test]
#[test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
fn test_platform_versions_live() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = blocking_client()? else {
        return Ok(());
    };
    let versions: VersionsResponse = centreon.json_response_body(&Versions)?;
    assert!(
        !versions.web.version.is_empty(),
        "a live instance should report its web version"
    );
    Ok(())
}

#[traced_test]
#[tokio::test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
async fn test_platform_versions_live_async() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = async_client()? else {
        return Ok(());
    };
    let versions: VersionsResponse = centreon.json_response_body(&Versions).await?;
    assert!(
        !versions.web.version.is_empty(),
        "a live instance should report its web version"
    );
    Ok(())
}

#[traced_test]
#[test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
fn test_monitoring_resources_live() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = blocking_client()? else {
        return Ok(());
    };
    let endpoint = ListResources::builder().build()?;
    let resources: Vec<Resource> = centreon.json_response_body_all_pages(&endpoint)?;
    tracing::info!(count = resources.len(), "listed monitoring resources");
    Ok(())
}

#[traced_test]
#[tokio::test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
async fn test_monitoring_resources_live_async() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = async_client()? else {
        return Ok(());
    };
    let endpoint = ListResources::builder().build()?;
    let resources: Vec<Resource> = centreon.json_response_body_all_pages(&endpoint).await?;
    tracing::info!(count = resources.len(), "listed monitoring resources");
    Ok(())
}

#[traced_test]
#[test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
fn test_monitoring_acknowledgements_live() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = blocking_client()? else {
        return Ok(());
    };
    let endpoint = ListAcknowledgements::builder().build()?;
    let acknowledgements: Vec<Acknowledgement> =
        centreon.json_response_body_all_pages(&endpoint)?;
    tracing::info!(
        count = acknowledgements.len(),
        "listed monitoring acknowledgements"
    );
    Ok(())
}

#[traced_test]
#[tokio::test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
async fn test_monitoring_acknowledgements_live_async() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = async_client()? else {
        return Ok(());
    };
    let endpoint = ListAcknowledgements::builder().build()?;
    let acknowledgements: Vec<Acknowledgement> =
        centreon.json_response_body_all_pages(&endpoint).await?;
    tracing::info!(
        count = acknowledgements.len(),
        "listed monitoring acknowledgements"
    );
    Ok(())
}

#[traced_test]
#[test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
fn test_monitoring_downtimes_live() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = blocking_client()? else {
        return Ok(());
    };
    let endpoint = ListDowntimes::builder().build()?;
    let downtimes: Vec<Downtime> = centreon.json_response_body_all_pages(&endpoint)?;
    tracing::info!(count = downtimes.len(), "listed monitoring downtimes");
    Ok(())
}

#[traced_test]
#[tokio::test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
async fn test_monitoring_downtimes_live_async() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = async_client()? else {
        return Ok(());
    };
    let endpoint = ListDowntimes::builder().build()?;
    let downtimes: Vec<Downtime> = centreon.json_response_body_all_pages(&endpoint).await?;
    tracing::info!(count = downtimes.len(), "listed monitoring downtimes");
    Ok(())
}

#[traced_test]
#[test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
fn test_configuration_hosts_live() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = blocking_client()? else {
        return Ok(());
    };
    let endpoint = ListHosts::builder().build()?;
    let hosts: Vec<Host> = centreon.json_response_body_all_pages(&endpoint)?;
    tracing::info!(count = hosts.len(), "listed configuration hosts");
    Ok(())
}

#[traced_test]
#[tokio::test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
async fn test_configuration_hosts_live_async() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = async_client()? else {
        return Ok(());
    };
    let endpoint = ListHosts::builder().build()?;
    let hosts: Vec<Host> = centreon.json_response_body_all_pages(&endpoint).await?;
    tracing::info!(count = hosts.len(), "listed configuration hosts");
    Ok(())
}

#[traced_test]
#[test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
fn test_configuration_host_groups_live() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = blocking_client()? else {
        return Ok(());
    };
    let endpoint = ListHostGroups::builder().build()?;
    let groups: Vec<HostGroup> = centreon.json_response_body_all_pages(&endpoint)?;
    tracing::info!(count = groups.len(), "listed configuration host groups");
    Ok(())
}

#[traced_test]
#[tokio::test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
async fn test_configuration_host_groups_live_async() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = async_client()? else {
        return Ok(());
    };
    let endpoint = ListHostGroups::builder().build()?;
    let groups: Vec<HostGroup> = centreon.json_response_body_all_pages(&endpoint).await?;
    tracing::info!(count = groups.len(), "listed configuration host groups");
    Ok(())
}

#[traced_test]
#[test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
fn test_configuration_services_live() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = blocking_client()? else {
        return Ok(());
    };
    let endpoint = ListServices::builder().build()?;
    let services: Vec<Service> = centreon.json_response_body_all_pages(&endpoint)?;
    tracing::info!(count = services.len(), "listed configuration services");
    Ok(())
}

#[traced_test]
#[tokio::test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
async fn test_configuration_services_live_async() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = async_client()? else {
        return Ok(());
    };
    let endpoint = ListServices::builder().build()?;
    let services: Vec<Service> = centreon.json_response_body_all_pages(&endpoint).await?;
    tracing::info!(count = services.len(), "listed configuration services");
    Ok(())
}

#[traced_test]
#[test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
fn test_configuration_service_groups_live() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = blocking_client()? else {
        return Ok(());
    };
    let endpoint = ListServiceGroups::builder().build()?;
    let groups: Vec<ServiceGroup> = centreon.json_response_body_all_pages(&endpoint)?;
    tracing::info!(count = groups.len(), "listed configuration service groups");
    Ok(())
}

#[traced_test]
#[tokio::test]
#[ignore = "live test against a Centreon instance, run with `cargo test -- --ignored` after `containers/centreon/up.sh`"]
async fn test_configuration_service_groups_live_async() -> Result<(), Box<dyn Error>> {
    let Some(centreon) = async_client()? else {
        return Ok(());
    };
    let endpoint = ListServiceGroups::builder().build()?;
    let groups: Vec<ServiceGroup> = centreon.json_response_body_all_pages(&endpoint).await?;
    tracing::info!(count = groups.len(), "listed configuration service groups");
    Ok(())
}
