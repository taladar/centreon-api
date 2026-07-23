---
id: monitoring-1
title: monitoring/resources listing
topic: monitoring
status: blocked
blocked_by: [query-1, query-2, auth-2]
---

`GET /monitoring/resources` — the unified host+service realtime status
listing and the flagship consumer of the search DSL and pagination.
`Pageable` endpoint with builder-struct parameters (resource types, states,
search, sort).
