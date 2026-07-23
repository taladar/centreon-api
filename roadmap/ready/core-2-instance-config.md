---
id: core-2
title: CentreonInstance config + CentreonAuth + TOML loading
topic: core
status: ready
---

`src/config.rs`: `CentreonInstance { url, api_version: Option<String>,
ca_certificate: Option<PathBuf>, auth: CentreonAuth }` with
`#[serde(flatten)]`-ed untagged `CentreonAuth` enum
(`Credentials { username, password }` or `StaticToken { token }`), loaded via
`from_config_file` (fs-err + toml) like icinga2-api's `Icinga2Instance`.
`api_version = None` means the `latest` URL segment.
