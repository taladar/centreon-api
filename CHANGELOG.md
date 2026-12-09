# Changelog

## 0.1.5 - 2026-12-09 09:16:48Z

### ⚙️ Miscellaneous Tasks

- *(dependencies)* Update dependencies

## 0.1.4 - 2026-12-07 15:40:15Z

### ⚙️ Miscellaneous Tasks

- *(dependencies)* Update dependencies

## 0.1.3 - 2026-12-04 09:59:46Z

### ⚙️ Miscellaneous Tasks

- *(container)* Ignore hadolint DL3064 for the test admin password
- *(dependencies)* Update dependencies

## 0.1.2 - 2026-11-23 11:32:11Z

### ⚙️ Miscellaneous Tasks

- *(dependencies)* Update dependencies

## 0.1.1 - 2026-11-16 15:18:54Z

### 🚀 Features

- *(core)* Add error enum (core-1)
- *(core)* Add CentreonInstance config with CentreonAuth and TOML loading
  (core-2)
- *(core)* Add serde helpers for datetimes, empty-string-None and int-bool flags
  (core-3)
- *(core)* Add Endpoint trait, marker traits and QueryParams machinery (core-4)
- *(core)* Add Centreon and CentreonAsync clients with rest() choke point
  (core-5)
- *(auth)* Add login/logout endpoints, token cache and client login()/logout()
  (auth-1)
- *(auth)* Add lazy ensure_token login and 401/403 re-login-retry-once (auth-2)
- *(auth)* Surface 401/403 as AuthTokenRejected without retry for static tokens
  (auth-3)
- *(platform)* Add platform versions endpoint as first real endpoint
  (platform-1)
- *(query)* Add ResponsePage and json_response_body_page/all_pages (query-1)
- *(query)* Add search/sort DSL serializing to Centreon operator JSON (query-2)
- *(query)* Add AllPages iterator and AllPagesAsync stream (query-3)
- *(monitoring)* Add monitoring/resources listing endpoint (monitoring-1)
- *(monitoring)* Add acknowledgement endpoints (monitoring-2)
- *(monitoring)* Add downtime endpoints (monitoring-3)
- *(config)* Add configuration/hosts listing endpoint (config-1)
- *(config)* Add host group and service group listing endpoints (config-2)
- *(config)* Add configuration/services listing endpoint (config-3)

### 📚 Documentation

- *(readme)* Add capability matrix (docs-1)

### 🧪 Testing

- *(fixtures)* Add OpenAPI-spec fixture tests (testing-1)
- *(container)* Add podman Centreon integration-test target (testing-2)
- *(live)* Add ignored live integration tests wired to the container (testing-3)

### ⚙️ Miscellaneous Tasks

- *(init)* Initial commit with cargo-generate output
- *(roadmap)* Add per-item roadmap tree with initial centreon-api work items
- *(dependencies)* Update dependencies

## 0.1.0

Initial Release
