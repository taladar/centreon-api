---
id: testing-1
title: fixture tests: canned JSON from OpenAPI spec examples + DSL serialization
topic: testing
status: blocked
blocked_by: [query-2, core-5]
---

Mandatory offline test tier: canned JSON fixtures taken from the per-version
OpenAPI spec (`centreon/doc/API/centreon-api.yaml` in the
github.com/centreon/centreon repo) deserialized through the real response
types, search/sort DSL serialization round-trips, and URL/query-parameter
construction assertions. `cargo test` must pass with no network.
