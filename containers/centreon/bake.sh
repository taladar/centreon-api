#!/bin/bash
# Snapshot the currently-installed test container into a ready-to-run image so
# future ./up.sh (or a CI job) boots an already-installed Centreon in seconds
# instead of re-running the multi-minute first-boot install.
#
# Usage: ./up.sh   # create + install the container once
#        ./bake.sh  # commit it to $CENTREON_IMAGE_READY
# Thereafter a fresh ./up.sh (after ./down.sh --rm) starts from the ready image.
set -euo pipefail

# shellcheck disable=SC1090,SC1091
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/common.sh"

if ! "${ENGINE}" container exists "${CENTREON_CONTAINER}" 2>/dev/null; then
  echo "Container ${CENTREON_CONTAINER} does not exist; run ./up.sh first." >&2
  exit 1
fi

echo "Committing ${CENTREON_CONTAINER} to ${CENTREON_IMAGE_READY} ..."
# Preserve the systemd entrypoint and stop signal in the committed image.
"${ENGINE}" commit \
  --change 'CMD ["/sbin/init"]' \
  --change 'STOPSIGNAL SIGRTMIN+3' \
  "${CENTREON_CONTAINER}" "${CENTREON_IMAGE_READY}"

echo "Baked ${CENTREON_IMAGE_READY}."
