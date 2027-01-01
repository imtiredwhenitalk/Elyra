#!/usr/bin/env bash
# No network, server or deployment files required.
set -Eeuo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/domain.sh"
for host in cloud.test team-one.cloud.test xn--e1afmkfd.test; do
  valid_domain "$host"
done
for host in "" localhost .test cloud.test. cloud..test -host.test host-.test \
  '*.test' 'https://cloud.test' 'cloud.test/path' 'cloud.test:443' '127.0.0.1' \
  "$(printf 'a%.0s' {1..64}).test"; do
  if valid_domain "$host"; then echo "Invalid host accepted" >&2; exit 1; fi
done
[[ "$(managed_origins 'https://' '' 'https://')" == '' ]]
[[ "$(managed_origins '' https://cloud.test '')" == https://cloud.test ]]
[[ "$(managed_origins https://old.test https://cloud.test 'https://old.test, https://ui.test,https://cloud.test,*')" == 'https://cloud.test,https://ui.test' ]]
[[ "$(managed_origins https://cloud.test '' 'https://cloud.test,https://ui.test')" == 'https://ui.test' ]]
echo "Domain checks passed."
