#!/bin/bash
# Build the base image for the Centreon integration-test container.
#
# This is cheap: it only produces a systemd AlmaLinux 9 image with Centreon's
# unattended installer wired to run on first boot. The heavy Centreon install
# happens the first time the container boots (see up.sh / firstboot.sh).
set -euo pipefail

# shellcheck disable=SC1090,SC1091
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/common.sh"

echo "Building ${CENTREON_IMAGE_BASE} (Centreon ${CENTREON_VERSION}, repo ${CENTREON_REPO}) ..."
"${ENGINE}" build \
  --build-arg "CENTREON_VERSION=${CENTREON_VERSION}" \
  --build-arg "CENTREON_REPO=${CENTREON_REPO}" \
  --build-arg "CENTREON_ADMIN_PASSWORD=${CENTREON_ADMIN_PASSWORD}" \
  -t "${CENTREON_IMAGE_BASE}" \
  -f "${SCRIPT_DIR}/Containerfile" \
  "${SCRIPT_DIR}"

echo "Built ${CENTREON_IMAGE_BASE}."
echo "Next: ./up.sh   (first boot installs Centreon and can take several minutes)"
