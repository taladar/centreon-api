//! Authentication endpoints of the Centreon REST API: `POST login` to
//! retrieve a session token and `GET logout` to delete it again
//!
//! Usually there is no need to use these endpoint types directly, the
//! [Centreon](crate::api::Centreon) and [CentreonAsync](crate::api::CentreonAsync)
//! clients use them internally in their `login()`/`logout()` methods and
//! manage the token cache for you

use std::borrow::Cow;

use derive_builder::Builder;
use reqwest::Method;
use serde::{Deserialize, Serialize};

use crate::api::{Endpoint, NoPagination, ReturnsJsonResponse};

/// the `credentials` object inside the `security` object of the login
/// request body
#[derive(Debug, Serialize)]
struct LoginRequestCredentials<'a> {
    /// the username to authenticate with
    login: &'a str,
    /// the password to authenticate with
    password: &'a str,
}

/// the `security` wrapper object of the login request body
#[derive(Debug, Serialize)]
struct LoginRequestSecurity<'a> {
    /// the credentials to authenticate with
    credentials: LoginRequestCredentials<'a>,
}

/// the login request body
#[derive(Debug, Serialize)]
struct LoginRequestBody<'a> {
    /// the security wrapper object required by Centreon
    security: LoginRequestSecurity<'a>,
}

/// The endpoint for `POST login`, exchanging username and password for a
/// session token.
///
/// Centreon session tokens are deleted server-side when they have not been
/// used for more than one hour.
#[derive(Debug, Clone, Builder)]
#[builder(build_fn(error = "crate::Error"))]
pub struct Login<'a> {
    /// the username (called `login` by Centreon) to authenticate with
    #[builder(setter(into))]
    login: Cow<'a, str>,
    /// the password to authenticate with
    #[builder(setter(into))]
    password: Cow<'a, str>,
}

impl<'a> Login<'a> {
    /// Create a builder for the endpoint.
    #[must_use]
    pub fn builder() -> LoginBuilder<'a> {
        LoginBuilder::default()
    }
}

impl Endpoint for Login<'_> {
    fn method(&self) -> Method {
        Method::POST
    }

    fn endpoint(&self) -> Cow<'static, str> {
        "login".into()
    }

    fn body(&self) -> Result<Option<(&'static str, Vec<u8>)>, crate::Error> {
        let body = LoginRequestBody {
            security: LoginRequestSecurity {
                credentials: LoginRequestCredentials {
                    login: &self.login,
                    password: &self.password,
                },
            },
        };
        let mut data = Vec::new();
        let mut serializer = serde_json::Serializer::new(&mut data);
        serde_path_to_error::serialize(&body, &mut serializer)?;
        Ok(Some(("application/json", data)))
    }
}

impl ReturnsJsonResponse for Login<'_> {}
impl NoPagination for Login<'_> {}

/// the `contact` object of the login response, describing the user that
/// logged in
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LoginContact {
    /// the contact id
    pub id: u64,
    /// the contact name
    pub name: String,
    /// the contact alias (the username used to log in)
    pub alias: String,
    /// the contact email address
    pub email: Option<String>,
    /// whether the contact is an admin user
    pub is_admin: bool,
}

/// the `security` object of the login response, holding the session token
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LoginSecurity {
    /// the session token to authenticate subsequent requests with
    pub token: String,
}

/// the login response
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LoginResponse {
    /// the user that logged in
    pub contact: LoginContact,
    /// the security object holding the session token
    pub security: LoginSecurity,
}

/// The endpoint for `GET logout`, deleting the session token used to
/// authenticate the request.
#[derive(Debug, Clone, Copy, Default)]
pub struct Logout;

impl Endpoint for Logout {
    fn method(&self) -> Method {
        Method::GET
    }

    fn endpoint(&self) -> Cow<'static, str> {
        "logout".into()
    }
}

impl ReturnsJsonResponse for Logout {}
impl NoPagination for Logout {}

/// the logout response
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LogoutResponse {
    /// the human-readable confirmation message, e.g. "Successful logout"
    pub message: String,
}

#[cfg(test)]
mod test {
    use super::{Login, LoginContact, LoginResponse, LoginSecurity, Logout, LogoutResponse};
    use crate::api::Endpoint as _;
    use pretty_assertions::assert_eq;
    use reqwest::Method;
    use std::error::Error;

    #[test]
    fn test_login_endpoint_body() -> Result<(), Box<dyn Error>> {
        let endpoint = Login::builder()
            .login("admin")
            .password("centreon")
            .build()?;
        assert_eq!(endpoint.method(), Method::POST);
        assert_eq!(endpoint.endpoint(), "login");
        let (mime, data) = endpoint.body()?.ok_or("expected a request body")?;
        assert_eq!(mime, "application/json");
        let parsed: serde_json::Value = serde_json::from_slice(&data)?;
        assert_eq!(
            parsed,
            serde_json::json!({
                "security": {
                    "credentials": {
                        "login": "admin",
                        "password": "centreon"
                    }
                }
            })
        );
        Ok(())
    }

    #[test]
    fn test_login_builder_missing_field_fails() {
        let result = Login::builder().login("admin").build();
        assert!(
            matches!(result, Err(crate::Error::UninitializedFieldInBuilder(_))),
            "building a Login endpoint without a password should fail"
        );
    }

    /// the login response example from the Centreon OpenAPI spec
    /// (`LoginAuthenticationResponse` in `centreon/doc/API/centreon-api.yaml`)
    #[test]
    fn test_parse_login_response() -> Result<(), Box<dyn Error>> {
        let parsed: LoginResponse = serde_json::from_str(
            r#"
            {
                "contact": {
                    "id": 3,
                    "name": "Admin",
                    "alias": "admin",
                    "email": "admin@localhost.com",
                    "is_admin": true
                },
                "security": {
                    "token": "9ed937d3911d212eae59300ac6977352"
                }
            }
            "#,
        )?;
        assert_eq!(
            parsed,
            LoginResponse {
                contact: LoginContact {
                    id: 3,
                    name: "Admin".to_string(),
                    alias: "admin".to_string(),
                    email: Some("admin@localhost.com".to_string()),
                    is_admin: true,
                },
                security: LoginSecurity {
                    token: "9ed937d3911d212eae59300ac6977352".to_string(),
                },
            }
        );
        Ok(())
    }

    #[test]
    fn test_logout_endpoint() -> Result<(), Box<dyn Error>> {
        let endpoint = Logout;
        assert_eq!(endpoint.method(), Method::GET);
        assert_eq!(endpoint.endpoint(), "logout");
        assert!(
            endpoint.body()?.is_none(),
            "logout should not have a request body"
        );
        Ok(())
    }

    /// the logout response example from the Centreon OpenAPI spec
    /// (`LogoutAuthenticationResponse` in `centreon/doc/API/centreon-api.yaml`)
    #[test]
    fn test_parse_logout_response() -> Result<(), Box<dyn Error>> {
        let parsed: LogoutResponse = serde_json::from_str(r#"{"message": "Successful logout"}"#)?;
        assert_eq!(
            parsed,
            LogoutResponse {
                message: "Successful logout".to_string(),
            }
        );
        Ok(())
    }
}
