---
id: core-3
title: serde helpers (datetimes, empty-string-None, int-bool)
topic: core
status: ready
---

`src/serde.rs` helpers adapted from icinga2-api: RFC3339/ISO8601 strings to
`time::OffsetDateTime`, empty string as `None`, and Centreon's 0/1 activate
flags as `bool`, each with serialize + deserialize direction.
