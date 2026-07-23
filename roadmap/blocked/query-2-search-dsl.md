---
id: query-2
title: search/sort DSL Serialize to operator JSON + query params
topic: query
status: blocked
blocked_by: [core-1]
---

`src/search.rs`: `Search` tree (`And`/`Or`/`Condition { field, op, value }`)
with the eleven operators (`$eq $neq $lt $le $gt $ge $lk $nk $in $ni $rg`)
and a manual `Serialize` impl producing the Centreon JSON search DSL, plus
`SortBy` serializing to `{"field": "ASC"}`. Both go URL-encoded into the
`search=` / `sort_by=` query parameters. Field names are plain strings for
now (see [[query-4]]).
