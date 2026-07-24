# Centreon integration-test container

A local, throwaway Centreon **central server** (centreon-web + engine + broker +
gorgone + a bundled MariaDB) to run the `centreon-api` crate's live integration
tests against. The only real Centreon reachable from here is a third-party
production system, which **must never** be used as a test target; this container
exists so the live tests have a safe, disposable instance instead.

## Why a from-scratch install and not a prebuilt image

There is **no official, supported Centreon container image** — the packages are
built to be installed onto a systemd-managed server, and Centreon has said their
own podman prototype is not public or supported. The community images on Docker
Hub are years stale (Centreon 19/20) and predate the REST API v2 surface this
crate targets.

So instead of a fragile third-party image, this setup starts from an AlmaLinux 9
systemd base (the distribution Centreon 24.10 targets) and runs Centreon's own
official `unattended.sh` installer on first boot — the same silent install a
real host would use, including the web-install wizard. That keeps the instance
current and version-pinned, at the cost of a slow first boot.

## Requirements

- `podman` (v4+; tested with 6.x). `docker` also works — set
  `CONTAINER_ENGINE=docker`.
- Outbound network access to `download.centreon.com`, `packages.centreon.com`,
  AlmaLinux and EPEL mirrors (first boot downloads the whole stack).
- A few GB of disk and ~2 GB RAM for the container.

## Usage

```text
cd containers/centreon
./build.sh          # build the base image (fast)
./up.sh             # create + boot the container; first boot installs Centreon
                    # (several minutes) and waits until the REST API answers
```

`up.sh` writes `centreon_test_instance.toml` (git-excluded) next to these
scripts. Point the live tests at it:

```text
CENTREON_TEST_INSTANCE_CONFIG=containers/centreon/centreon_test_instance.toml \
    cargo test -- --ignored
```

Web UI: <http://localhost:8080/centreon/> — `admin` / `Centreon!2024`.

Lifecycle:

```text
./down.sh           # stop the container, keep its installed state
./up.sh             # start it again quickly (no reinstall)
./down.sh --rm      # delete the container (next ./up.sh reinstalls from scratch)
```

### Fast recreation with a baked image

First boot is slow because it runs the full install. To snapshot the installed
instance into a ready-to-run image (e.g. for CI), install once and commit:

```text
./up.sh             # install once
./bake.sh           # commit to localhost/centreon-api-test:24.10
./down.sh --rm
./up.sh             # now boots the already-installed image in seconds
```

## Configuration

All settings are environment variables with defaults (see `common.sh`):

| Variable | Default | Meaning |
| --- | --- | --- |
| `CENTREON_VERSION` | `24.10` | Centreon version to install |
| `CENTREON_API_VERSION` | `latest` | REST API path segment (`latest`, `v24.10`, …) |
| `CENTREON_REPO` | `stable` | Centreon repo (`stable`, `testing-release`, …) |
| `CENTREON_ADMIN_PASSWORD` | `Centreon!2024` | password set for `admin` |
| `CENTREON_HOST_PORT` | `8080` | host port mapped to container `:80` |
| `CENTREON_CONTAINER` | `centreon-api-test` | container name |
| `CENTREON_INSTALL_TIMEOUT` | `1800` | seconds `up.sh` waits for first-boot install |
| `CENTREON_API_TIMEOUT` | `300` | seconds `up.sh` then waits for the API |
| `CONTAINER_ENGINE` | `podman` | `podman` or `docker` |

## What gets seeded

`seed.sh` adds a host group, a service group, a host and a ping service via
CLAPI so the read endpoints the crate implements (`configuration/hosts`,
`configuration/hosts/groups`, `configuration/services`,
`configuration/services/groups`) return data. Seeding is best-effort: steps that
depend on a plugin pack that is not installed are skipped, not fatal.

## Files

| File | Purpose |
| --- | --- |
| `Containerfile` | systemd AlmaLinux 9 base with the first-boot install wired in |
| `firstboot.sh` | runs Centreon's `unattended.sh` + `seed.sh` on first boot |
| `centreon-firstboot.service` | one-shot unit that runs `firstboot.sh` |
| `seed.sh` | seeds demo monitoring objects via CLAPI |
| `common.sh` | shared settings + `wait_for_install`/`wait_for_api` helpers |
| `build.sh` / `up.sh` / `down.sh` / `bake.sh` | lifecycle helpers |
| `centreon_instance.toml.example` | documented instance-config format |

## Caveats

- Not for production or public exposure: HTTP only, a fixed throwaway admin
  password, and no persistence guarantees beyond the container's own storage.
- First boot needs internet and can take several minutes; a mirror hiccup will
  fail the install — `./down.sh --rm` and retry.
- `monitoring/resources` only shows live check results once the engine has run a
  check cycle after the seed's config export; give it a minute.
- The REST API version segment is picky: Centreon accepts `latest`, `beta`,
  `v<major>` or `v<major>.<minor>`, but a bare `24.10` is rejected with a 403.
  The generated instance TOML uses `CENTREON_API_VERSION` (default `latest`).
