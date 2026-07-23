//! Configuration related code

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// the authentication information for a Centreon instance
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum CentreonAuth {
    /// username and password used to log in via the authentication endpoint
    Credentials {
        /// username
        username: String,
        /// password
        password: String,
    },
    /// a static long-lived API token used directly without logging in
    StaticToken {
        /// the API token
        token: String,
    },
}

/// this represents the configuration for a Centreon instance we connect to
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CentreonInstance {
    /// the URL to connect to, without the `api/<version>` component or anything
    /// after that
    pub url: String,
    /// the API version to use as the URL path segment after api/, e.g. "24.10",
    /// None means the "latest" segment is used
    pub api_version: Option<String>,
    /// the CA certificate to use to validate the server certificate
    pub ca_certificate: Option<PathBuf>,
    /// the authentication information
    #[serde(flatten)]
    pub auth: CentreonAuth,
}

impl CentreonInstance {
    /// create a new Centreon instance from a TOML config file
    ///
    /// # Errors
    /// this fails if the configuration file can not be found or parsed
    pub fn from_config_file(path: &Path) -> Result<Self, crate::error::Error> {
        let content =
            fs_err::read_to_string(path).map_err(crate::error::Error::CouldNotReadConfigFile)?;
        let config: Self =
            toml::from_str(&content).map_err(crate::error::Error::CouldNotParseConfig)?;
        Ok(config)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use pretty_assertions::assert_eq;
    use std::error::Error;

    #[test]
    fn test_parse_config_with_credentials() -> Result<(), Box<dyn Error>> {
        let config: CentreonInstance = toml::from_str(
            r#"
            url = "https://centreon.example.com"
            username = "admin"
            password = "secret"
            "#,
        )?;
        assert_eq!(
            config,
            CentreonInstance {
                url: "https://centreon.example.com".to_string(),
                api_version: None,
                ca_certificate: None,
                auth: CentreonAuth::Credentials {
                    username: "admin".to_string(),
                    password: "secret".to_string(),
                },
            }
        );
        Ok(())
    }

    #[test]
    fn test_parse_config_with_static_token() -> Result<(), Box<dyn Error>> {
        let config: CentreonInstance = toml::from_str(
            r#"
            url = "https://centreon.example.com"
            api_version = "24.10"
            ca_certificate = "/etc/ssl/certs/centreon-ca.pem"
            token = "some-long-lived-token"
            "#,
        )?;
        assert_eq!(
            config,
            CentreonInstance {
                url: "https://centreon.example.com".to_string(),
                api_version: Some("24.10".to_string()),
                ca_certificate: Some(PathBuf::from("/etc/ssl/certs/centreon-ca.pem")),
                auth: CentreonAuth::StaticToken {
                    token: "some-long-lived-token".to_string(),
                },
            }
        );
        Ok(())
    }

    #[test]
    fn test_parse_config_without_auth_fails() {
        let result: Result<CentreonInstance, _> = toml::from_str(
            r#"
            url = "https://centreon.example.com"
            "#,
        );
        assert!(
            result.is_err(),
            "config without credentials or token should fail to parse"
        );
    }
}
