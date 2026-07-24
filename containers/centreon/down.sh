#!/bin/bash
# Stop the Centreon integration-test container. Pass --rm to also delete it (and
# the generated instance TOML), discarding the installed Centreon state so the
# next ./up.sh reinstalls from scratch.
set -euo pipefail

# shellcheck disable=SC1090,SC1091
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/common.sh"

remove=0
[[ "${1:-}" = "--rm" ]] && remove=1

if "${ENGINE}" container exists "${CENTREON_CONTAINER}" 2>/dev/null; then
  echo "Stopping ${CENTREON_CONTAINER} ..."
  "${ENGINE}" stop "${CENTREON_CONTAINER}" >/dev/null || true
  if [[ "${remove}" -eq 1 ]]; then
    echo "Removing ${CENTREON_CONTAINER} ..."
    "${ENGINE}" rm "${CENTREON_CONTAINER}" >/dev/null || true
    rm -f "${CENTREON_INSTANCE_TOML}"
  fi
else
  echo "No container named ${CENTREON_CONTAINER}."
fi
