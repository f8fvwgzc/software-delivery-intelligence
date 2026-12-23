#!/usr/bin/env bash
# Builds the gateway, dumps its OpenAPI document to contracts/openapi.json and
# writes the desktop client's models and calls from it. Pass --check to only
# say whether both are up to date.
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ "${1:-}" == "--check" ]]; then
  cargo run -q -p sdi-gateway -- --print-openapi | diff -u contracts/openapi.json - || {
    echo "contracts/openapi.json is out of date: run scripts/api-contract.sh" >&2
    exit 1
  }
else
  cargo run -q -p sdi-gateway -- --print-openapi > contracts/openapi.json
  echo "wrote contracts/openapi.json"
fi
(cd desktop && cargo run -q -p sdi-client-codegen -- "$@")
