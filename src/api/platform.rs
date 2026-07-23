//! Platform endpoints of the Centreon REST API, currently just
//! `GET platform/versions` which lists the versions of the Centreon web
//! platform and its installed modules and widgets
//!
//! Since it has a small response and requires no parameters,
//! [Versions] is also useful as a smoke test that the instance URL,
//! authentication and response parsing all work

use std::borrow::Cow;
use std::collections::HashMap;

use reqwest::Method;
use serde::Deserialize;

use crate::api::{Endpoint, NoPagination, ReturnsJsonResponse};

/// The endpoint for `GET platform/versions`, listing the versions of the
/// Centreon web platform and its installed modules and widgets.
#[derive(Debug, Clone, Copy, Default)]
pub struct Versions;

impl Endpoint for Versions {
    fn method(&self) -> Method {
        Method::GET
    }

    fn endpoint(&self) -> Cow<'static, str> {
        "platform/versions".into()
    }
}

impl ReturnsJsonResponse for Versions {}
impl NoPagination for Versions {}

/// the version of a single platform component (the web platform itself, a
/// module or a widget)
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ComponentVersion {
    /// the full version, e.g. "22.04.0"
    pub version: String,
    /// the major version, e.g. "22"
    pub major: String,
    /// the minor version, e.g. "04"
    pub minor: String,
    /// the fix version, e.g. "0"
    pub fix: String,
}

/// the versions response
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct VersionsResponse {
    /// the version of the Centreon web platform itself
    pub web: ComponentVersion,
    /// the versions of the installed modules, keyed by module name
    pub modules: HashMap<String, ComponentVersion>,
    /// the versions of the installed widgets, keyed by widget name
    pub widgets: HashMap<String, ComponentVersion>,
}

#[cfg(test)]
mod test {
    use super::{ComponentVersion, Versions, VersionsResponse};
    use crate::api::Endpoint as _;
    use pretty_assertions::assert_eq;
    use reqwest::Method;
    use std::error::Error;

    #[test]
    fn test_versions_endpoint() -> Result<(), Box<dyn Error>> {
        let endpoint = Versions;
        assert_eq!(endpoint.method(), Method::GET);
        assert_eq!(endpoint.endpoint(), "platform/versions");
        let mut url = url::Url::parse("https://example.com/centreon/api/latest/")?;
        url = url.join(&endpoint.endpoint())?;
        endpoint.parameters().add_to_url(&mut url);
        assert_eq!(
            url.as_str(),
            "https://example.com/centreon/api/latest/platform/versions"
        );
        assert!(
            endpoint.body()?.is_none(),
            "versions should not have a request body"
        );
        Ok(())
    }

    /// the versions response example from the Centreon OpenAPI spec
    /// (`Platform/Versions.yaml` and `Platform/Schema/Version.yaml` in
    /// `centreon/doc/API/latest/onPremise`)
    #[test]
    fn test_parse_versions_response() -> Result<(), Box<dyn Error>> {
        let parsed: VersionsResponse = serde_json::from_str(
            r#"
            {
                "web": {
                    "version": "22.04.0",
                    "major": "22",
                    "minor": "04",
                    "fix": "0"
                },
                "modules": {
                    "centreon-autodiscovery-server": {
                        "version": "22.04.0",
                        "major": "22",
                        "minor": "04",
                        "fix": "0"
                    }
                },
                "widgets": {
                    "engine-status": {
                        "version": "22.04.0",
                        "major": "22",
                        "minor": "04",
                        "fix": "0"
                    }
                }
            }
            "#,
        )?;
        let component = ComponentVersion {
            version: "22.04.0".to_string(),
            major: "22".to_string(),
            minor: "04".to_string(),
            fix: "0".to_string(),
        };
        assert_eq!(
            parsed,
            VersionsResponse {
                web: component.clone(),
                modules: std::collections::HashMap::from([(
                    "centreon-autodiscovery-server".to_string(),
                    component.clone()
                )]),
                widgets: std::collections::HashMap::from([(
                    "engine-status".to_string(),
                    component
                )]),
            }
        );
        Ok(())
    }
}
