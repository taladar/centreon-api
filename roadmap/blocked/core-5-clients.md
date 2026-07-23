---
id: core-5
title: Centreon + CentreonAsync clients, request choke point, json_response_body
topic: core
status: blocked
blocked_by: [core-2, core-4]
---

`src/api.rs`: `Centreon` (blocking) and `CentreonAsync` clients built from a
`CentreonInstance` (user agent, JSON headers, optional custom CA cert as in
icinga2-api's `from_instance_config`), a single `rest()` choke point per
client, `ignore_response_body` and `json_response_body` (bound on
`NoPagination`). Non-2xx responses are parsed as `{code, message}` into
`Error::ApiError` before attempting the success deserialize; 2xx bodies go
through `serde_path_to_error` with the offending-fragment logging.
