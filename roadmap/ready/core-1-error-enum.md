---
id: core-1
title: error enum
topic: core
status: ready
---

Single `thiserror` enum in `src/error.rs` modeled on the icinga2-api and
redmine-api error enums: config/TLS/url/reqwest/builder variants,
`SerdeJsonError` via `serde_path_to_error`, `EmptyResponseBody`,
`NonObjectResponseBody`, `PaginationKeyMissing`/`PaginationKeyHasWrongType`,
plus Centreon-specific `LoginFailed`, `ApiError { status, code, message }`,
`AuthTokenRejected` and `ReloginFailedAfterTokenExpiry`.
