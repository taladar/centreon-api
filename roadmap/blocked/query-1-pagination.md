---
id: query-1
title: ResponsePage + json_response_body_page/all_pages + meta parsing
topic: query
status: blocked
blocked_by: [core-5]
---

Centreon list endpoints return `{"result": [...], "meta": {page, limit,
search, sort_by, total}}` with 1-based `page` + `limit` query parameters
(not Redmine's offset/limit). Add `ResponsePage<T>` and the
`json_response_body_page` / `json_response_body_all_pages` client methods
bound on `Pageable`, so calling the non-paginating method on a paginating
endpoint is a compile error.
