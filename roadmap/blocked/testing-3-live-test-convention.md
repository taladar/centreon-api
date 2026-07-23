---
id: testing-3
title: live-test convention wired to container
topic: testing
status: blocked
blocked_by: [testing-2]
---

icinga2-api-style live tests (dotenvy + `CENTREON_TEST_INSTANCE_CONFIG`
pointing at a git-excluded `*_instance.toml`, `#[traced_test]`, blocking +
async pairs) but marked `#[ignore]` so the default suite passes without an
instance; run with `cargo test -- --ignored` against the container.
