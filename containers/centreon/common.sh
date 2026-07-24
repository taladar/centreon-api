#!/bin/bash
# Shared settings for the Centreon test-container helper scripts. Every value can
# be overridden from the environment. Sourced by build.sh / up.sh / down.sh /
# bake.sh.
#
# These assignments are consumed by the scripts that source this file, so they
# read as "unused" here.
# shellcheck disable=SC2034

CENTREON_VERSION="${CENTREON_VERSION:-24.10}"
CENTREON_REPO="${CENTREON_REPO:-stable}"

# API version *path segment* used in the REST URL (api/<segment>/...). This is
# NOT the same as CENTREON_VERSION: Centreon only accepts "latest", "beta",
# "v<major>" or "v<major>.<minor>" here (a bare "24.10" is rejected with 403).
# "latest" always resolves to the installed version and matches the crate's
# default; use "v24.10" to exercise version pinning.
CENTREON_API_VERSION="${CENTREON_API_VERSION:-latest}"
# Throwaway local-test password for the `admin` account. Not a real secret.
CENTREON_ADMIN_PASSWORD="${CENTREON_ADMIN_PASSWORD:-Centreon!2024}"

# Host port that maps to the container's :80 (centreon-web).
CENTREON_HOST_PORT="${CENTREON_HOST_PORT:-8080}"

CENTREON_CONTAINER="${CENTREON_CONTAINER:-centreon-api-test}"
CENTREON_IMAGE_BASE="${CENTREON_IMAGE_BASE:-localhost/centreon-api-test-base:${CENTREON_VERSION}}"
CENTREON_IMAGE_READY="${CENTREON_IMAGE_READY:-localhost/centreon-api-test:${CENTREON_VERSION}}"

# Container engine. podman is assumed; docker works too (the CLI is compatible).
ENGINE="${CONTAINER_ENGINE:-podman}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# The instance TOML written by up.sh and consumed by the live tests via
# CENTREON_TEST_INSTANCE_CONFIG. Git-excluded (see ../../.gitignore).
CENTREON_INSTANCE_TOML="${CENTREON_INSTANCE_TOML:-${SCRIPT_DIR}/centreon_test_instance.toml}"

# The URL a client on the host uses to reach centreon-web (without api/<version>).
CENTREON_BASE_URL="http://localhost:${CENTREON_HOST_PORT}/centreon"

# Wait until the one-time first-boot installer has finished. The REST API login
# endpoint comes up *during* the install (after the web-install wizard) but
# before seed.sh has run, so waiting only on the API would race the seeding;
# wait on the sentinel firstboot.sh touches on success instead. A pre-baked
# ready image already has the sentinel, so this returns immediately for it.
# $1 = timeout in seconds (default 1800).
wait_for_install() {
  local timeout="${1:-1800}"
  local deadline=$(($(date +%s) + timeout))
  echo "Waiting for the first-boot Centreon install to finish (up to ${timeout}s) ..."
  while [[ "$(date +%s)" -lt "${deadline}" ]]; do
    if "${ENGINE}" exec "${CENTREON_CONTAINER}" \
      test -f /var/lib/centreon-firstboot.done 2>/dev/null; then
      echo "First-boot install finished."
      return 0
    fi
    if [[ "$("${ENGINE}" exec "${CENTREON_CONTAINER}" \
      systemctl is-active centreon-firstboot.service 2>/dev/null)" = "failed" ]]; then
      echo "ERROR: the first-boot Centreon install failed. Recent log:" >&2
      "${ENGINE}" exec "${CENTREON_CONTAINER}" \
        journalctl -u centreon-firstboot.service --no-pager 2>/dev/null | tail -30 >&2
      return 1
    fi
    sleep 10
  done
  echo "ERROR: timed out waiting for the first-boot install." >&2
  return 1
}

# Poll the REST API login endpoint until it returns a token or we time out.
# $1 = timeout in seconds (default 900).
wait_for_api() {
  local timeout="${1:-900}"
  local deadline=$(($(date +%s) + timeout))
  local url="${CENTREON_BASE_URL}/api/${CENTREON_API_VERSION}/login"
  local body
  body=$(printf '{"security":{"credentials":{"login":"admin","password":"%s"}}}' \
    "${CENTREON_ADMIN_PASSWORD}")
  echo "Waiting for the Centreon REST API at ${url} (up to ${timeout}s) ..."
  while [[ "$(date +%s)" -lt "${deadline}" ]]; do
    if curl -fsS -m 10 -X POST "${url}" \
      -H 'Content-Type: application/json' \
      -d "${body}" 2>/dev/null | grep -q '"token"'; then
      echo "REST API is ready."
      return 0
    fi
    sleep 10
  done
  echo "ERROR: timed out waiting for the Centreon REST API." >&2
  return 1
}
