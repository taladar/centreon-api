# centreon-api

centreon-api:
[![Crates.io Version centreon-api](https://img.shields.io/crates/v/centreon-api)](https://crates.io/crates/centreon-api)
[![lib.rs Version centreon-api](https://img.shields.io/crates/v/centreon-api?label=lib.rs)](https://lib.rs/crates/centreon-api)
[![docs.rs centreon-api](https://img.shields.io/docsrs/centreon-api)](https://docs.rs/centreon-api/latest/centreon-api)
[![Dependency status centreon-api](https://deps.rs/crate/centreon-api/latest/status.svg)](https://deps.rs/crate/centreon-api/)

Rust client for the
[Centreon REST API v2](https://docs.centreon.com/docs/api/rest-api-v2/).

The client comes in a blocking flavour ([`Centreon`](crate::Centreon)) and an
async flavour ([`CentreonAsync`](crate::CentreonAsync)), both built on top of a
shared [`Endpoint`](crate::Endpoint) abstraction. Every supported API endpoint
is a typed request struct with a builder; you hand it to the client, which
authenticates, performs the request and deserializes the response.

## Capabilities

The Centreon REST API is large; this crate covers a subset of it. The table
below lists what is implemented today. "✅" means supported, "❌" means not yet
implemented.

### Authentication

| Capability | Endpoint | Status |
| --- | --- | --- |
| Login (session token) | `POST login` | ✅ |
| Logout | `GET logout` | ✅ |
| Lazy token acquisition + re-login retry on 401/403 | — | ✅ |
| Static long-lived API token | — | ✅ |

Authentication is handled transparently by the client — there is normally no
need to call the login/logout endpoints directly.

### Platform

| Capability | Endpoint | Status |
| --- | --- | --- |
| Platform / module / widget versions | `GET platform/versions` | ✅ |

### Realtime monitoring

| Capability | Endpoint | Status |
| --- | --- | --- |
| List resources (hosts + services, unified) | `GET monitoring/resources` | ✅ |
| List acknowledgements | `GET monitoring/acknowledgements` | ✅ |
| Acknowledge a host | `POST monitoring/hosts/{host}/acknowledgements` | ✅ |
| Acknowledge a service | `POST monitoring/hosts/{host}/services/{service}/acknowledgements` | ✅ |
| List downtimes | `GET monitoring/downtimes` | ✅ |
| Schedule host downtime | `POST monitoring/hosts/{host}/downtimes` | ✅ |
| Schedule service downtime | `POST monitoring/hosts/{host}/services/{service}/downtimes` | ✅ |
| Delete a downtime | `DELETE monitoring/downtimes/{downtime}` | ✅ |
| Metrics / performance timeline | `GET monitoring/…/metrics` | ❌ |

### Configuration objects

| Capability | Endpoint | Status |
| --- | --- | --- |
| List hosts | `GET configuration/hosts` | ✅ |
| List host groups | `GET configuration/hosts/groups` | ✅ |
| List services | `GET configuration/services` | ✅ |
| List service groups | `GET configuration/services/groups` | ✅ |
| Read commands / time periods / contacts | — | ❌ |
| Create / update / delete config objects | — | ❌ |
| Poller config generate / reload / apply | — | ❌ |

### Query features

| Capability | Status |
| --- | --- |
| Pagination (page + limit, response metadata) | ✅ |
| Fetch-all-pages helper and page iterator/stream | ✅ |
| Search DSL (Centreon operator JSON) | ✅ |
| Sorting | ✅ |
| Typed per-endpoint search-field enums | ❌ |

## Not yet supported

- Reading configuration objects other than hosts, services and their groups
  (commands, time periods, contacts, …).
- Any write operations on configuration objects (create / update / delete) and
  poller configuration generation, reload and application.
- Realtime metrics / performance-data timeline endpoints.
- Typed, per-endpoint enumerations of the fields available for searching and
  sorting; searches are currently built from string field names.

Write endpoints that *are* implemented (acknowledgements and downtimes) have
not been exercised against a live instance as extensively as the read endpoints.

## Testing

The offline unit and fixture tests run with a plain `cargo test` and need no
Centreon instance.

Live integration tests (in `src/live_tests.rs`) that talk to a real instance
are all marked `#[ignore]`, so they are skipped by default and only run with:

```sh
cargo test -- --ignored
```

They read the instance config from the TOML file named by the
`CENTREON_TEST_INSTANCE_CONFIG` environment variable (optionally set in a
`.env` file, see `.env.example`). The `containers/centreon/` directory brings
up a disposable local Centreon in podman for exactly this purpose and writes
that config file; see its `README.md`. Never point the live tests at a
production instance.
