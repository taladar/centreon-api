---
id: core-4
title: Endpoint trait + marker traits + QueryParams port from redmine-api
topic: core
status: blocked
blocked_by: [core-1]
---

Port from `~/devel/saltation/redmine-api/src/api.rs`: the `Endpoint` trait
(`method`, `endpoint`, `parameters`, `body`), the marker traits
`ReturnsJsonResponse`, `NoPagination` and `Pageable` (the latter two with
`#[diagnostic::on_unimplemented]` messages pointing at the correct client
method), and the `QueryParams`/`ParamValue` machinery. For Centreon the
response wrapper key is always `result`, so `Pageable` is a pure marker.
