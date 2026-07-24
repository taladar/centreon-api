#!/bin/bash
# First-boot Centreon installer, run once by centreon-firstboot.service.
#
# Downloads Centreon's official unattended.sh and performs a full silent
# central-server install (packages + database + web-install wizard), then seeds
# a couple of demo monitoring objects so the read endpoints return data. On
# success it touches a sentinel so it never runs again.
set -euo pipefail

SENTINEL=/var/lib/centreon-firstboot.done
if [[ -f "${SENTINEL}" ]]; then
  echo "[centreon-firstboot] already installed; nothing to do."
  exit 0
fi

VERSION="${CENTREON_VERSION:-24.10}"
REPO="${CENTREON_REPO:-stable}"
ADMIN_PASSWORD="${CENTREON_ADMIN_PASSWORD:-Centreon!2024}"

echo "[centreon-firstboot] installing Centreon ${VERSION} (repo: ${REPO}) ..."
curl -fsSL "https://download.centreon.com/${VERSION}/unattended.sh" -o /tmp/unattended.sh

# -t central : install a central server (web + engine + broker + gorgone)
# -s         : silent, also drives the web-install wizard non-interactively
# -p         : password set for the `admin` account
bash /tmp/unattended.sh install \
  -t central \
  -v "${VERSION}" \
  -r "${REPO}" \
  -s \
  -p "${ADMIN_PASSWORD}" \
  -l INFO

echo "[centreon-firstboot] seeding demo monitoring objects ..."
if /usr/local/sbin/centreon-seed.sh "${ADMIN_PASSWORD}"; then
  echo "[centreon-firstboot] seed complete."
else
  echo "[centreon-firstboot] WARNING: seeding failed (non-fatal); the API is still usable."
fi

touch "${SENTINEL}"
echo "[centreon-firstboot] done. REST API ready at http://<host>/centreon/api/latest/"
