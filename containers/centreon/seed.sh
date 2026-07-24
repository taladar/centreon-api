#!/bin/bash
# Seed a minimal set of configuration objects via Centreon CLAPI so the read
# endpoints the centreon-api crate implements (configuration/hosts,
# configuration/hosts/groups, configuration/services, configuration/services/groups)
# return non-empty data against a freshly installed instance.
#
# Everything here is best-effort: a step that fails (e.g. a template missing
# because a plugin pack is not installed) is logged and skipped so a partial
# seed never fails the install. Called with the admin password as $1.
set -uo pipefail

ADMIN_PASSWORD="${1:?usage: seed.sh <admin-password>}"

clapi() {
  # -u/-p authenticate; remaining args are the CLAPI object/action/values.
  centreon -u admin -p "${ADMIN_PASSWORD}" "$@"
}

try() {
  local desc="$1"
  shift
  if clapi "$@"; then
    echo "[seed] ok: ${desc}"
  else
    echo "[seed] skipped (non-fatal): ${desc}"
  fi
}

# Groups first so the host/service can be attached to them.
try "host group Test-Hosts" -o HG -a ADD -v "Test-Hosts;Test host group"
try "service group Test-Services" -o SG -a ADD -v "Test-Services;Test service group"

# A host monitored by the local central poller. The template field is left empty
# because a bare Centreon central ships no host templates; the host still lists
# fine via configuration/hosts.
try "host Test-Host" -o HOST -a ADD -v "Test-Host;Test host;127.0.0.1;;Central;Test-Hosts"

# A bare central also ships no check commands or service templates, so build the
# minimum needed for a listable service: a trivial check command, a service
# template that uses it, then the service itself. /bin/true keeps this
# independent of any monitoring plugin being installed.
# STPL ADD takes three fields (description;alias;parent-template); the parent is
# left empty. The service then needs a check command and the check intervals set
# via SETPARAM.
try "command check-test-ok" -o CMD -a ADD -v "check-test-ok;check;/bin/true"
try "service template generic-test-service" -o STPL -a ADD -v "generic-test-service;Generic test service;"
try "service template check_command" -o STPL -a SETPARAM -v "generic-test-service;check_command;check-test-ok"
try "service template max_check_attempts" -o STPL -a SETPARAM -v "generic-test-service;max_check_attempts;3"
try "service template check interval" -o STPL -a SETPARAM -v "generic-test-service;normal_check_interval;5"
try "service template retry interval" -o STPL -a SETPARAM -v "generic-test-service;retry_check_interval;1"

try "service Test-Host/Ping" -o SERVICE -a ADD -v "Test-Host;Ping;generic-test-service"
# Service-group membership is set from the group side (SG addservice
# "group;host,service"), not with a SERVICE action.
try "service Test-Host/Ping in group" -o SG -a addservice -v "Test-Services;Test-Host,Ping"

# Export the configuration to the central poller and reload it so the objects
# become "live" for the monitoring endpoints too. Best-effort.
try "generate + reload central poller config" -a APPLYCFG -v "Central"

echo "[seed] finished."
