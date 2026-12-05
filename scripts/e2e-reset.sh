#!/usr/bin/env bash
# Reset the E2E docker stack to a pristine state.
#
# Epic 7 retrospective Action 4 (2026-04-17) — introduced after story 7-5
# discovery that an 11-hour-old stack with accumulated DB data broke 51
# tests on a single run. This script gives the dev-loop a one-shot reset
# equivalent to what CI does on every PR.
#
# Usage:
#     ./scripts/e2e-reset.sh
#
# What it does:
#   1. Takes down the E2E stack AND its volumes (-v), so the DB is wiped.
#   2. Rebuilds the `mybibli` image from the current working tree, stamped
#      with scripts/e2e-build-stamp.sh (commit, plus a digest of local
#      changes).
#   3. Brings the stack back up detached.
#   4. Waits for the app to answer `GET /login`.
#   5. #735 — reads the stamp the app serves (`X-Mybibli-Build` on /health)
#      and compares it with the one it built. The stamp is the protection:
#      the crate reads it with option_env!, so a new stamp makes cargo
#      rebuild it whatever another worktree left in the shared BuildKit
#      cache mounts (which `--no-cache` does not empty). Without git the
#      stamp is a one-off `unknown-<time>-<pid>`, so the check still means
#      something. On a mismatch the image is rebuilt once, with --no-cache
#      and a one-off `-rebuild-<time>` suffix on the stamp (forcing the
#      crate rebuild), then checked again; a second mismatch fails.
#
# Safe to run at any time. Does NOT touch the dev stack (docker-compose.yml
# in project root) — only tests/e2e/docker-compose.test.yml. Local dev DB
# state is preserved.
set -euo pipefail

PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
COMPOSE_FILE="${PROJECT_ROOT}/tests/e2e/docker-compose.test.yml"
# E2E_HOST_PORT flows into docker-compose.test.yml's host-port mapping
# (default 8080); the wait URL follows it unless E2E_APP_URL pins both.
APP_URL="${E2E_APP_URL:-http://localhost:${E2E_HOST_PORT:-8080}/login}"
WAIT_TIMEOUT="${E2E_WAIT_TIMEOUT:-120}"

if [[ ! -f "${COMPOSE_FILE}" ]]; then
    echo "error: ${COMPOSE_FILE} not found — run from the project tree."
    exit 1
fi

# shellcheck source=e2e-build-stamp.sh
source "${PROJECT_ROOT}/scripts/e2e-build-stamp.sh"
MYBIBLI_BUILD_SHA="$(build_stamp "${PROJECT_ROOT}")"
if [[ -z "${MYBIBLI_BUILD_SHA}" || "${MYBIBLI_BUILD_SHA}" == "unknown" ]]; then
    # No git (an exported tree): a stamp of its own for this run, so cargo
    # rebuilds the crate and the comparison below still proves something.
    MYBIBLI_BUILD_SHA="unknown-$(date +%s%N)-$$"
    echo "→ No git commit for this tree: using the one-off stamp ${MYBIBLI_BUILD_SHA}"
fi
export MYBIBLI_BUILD_SHA

# /health on the same origin as the wait URL, whatever path E2E_APP_URL
# names (E2E_HEALTH_URL overrides it).
if [[ "${APP_URL}" =~ ^(https?://[^/]+) ]]; then
    HEALTH_URL="${E2E_HEALTH_URL:-${BASH_REMATCH[1]}/health}"
else
    HEALTH_URL="${E2E_HEALTH_URL:-${APP_URL%/login}/health}"
fi

wait_for_app() {
    local elapsed=0
    echo "→ Waiting for app at ${APP_URL} (timeout ${WAIT_TIMEOUT}s)..."
    until curl -sf --max-time 10 "${APP_URL}" > /dev/null 2>&1; do
        if (( elapsed >= WAIT_TIMEOUT )); then
            echo "error: app did not become ready within ${WAIT_TIMEOUT}s."
            echo "     Last compose state:"
            docker compose -f "${COMPOSE_FILE}" ps
            exit 1
        fi
        sleep 2
        elapsed=$(( elapsed + 2 ))
    done
}

# The stamp the running binary was built with, or "" when /health sends none.
served_stamp() {
    curl -s --max-time 10 -D - -o /dev/null "${HEALTH_URL}" |
        tr -d '\r' |
        awk 'tolower($1) == "x-mybibli-build:" { print $2 }' || true
}

echo "→ Build stamp: ${MYBIBLI_BUILD_SHA}"

echo "→ Tearing down E2E stack and removing volumes..."
docker compose -f "${COMPOSE_FILE}" down -v

echo "→ Rebuilding mybibli image + starting stack..."
docker compose -f "${COMPOSE_FILE}" up -d --build mybibli

wait_for_app

served="$(served_stamp)"
if [[ "${served}" != "${MYBIBLI_BUILD_SHA}" ]]; then
    echo "→ The stack serves build '${served:-none}', not '${MYBIBLI_BUILD_SHA}' (#735): rebuilding once with a fresh stamp and without the layer cache..."
    MYBIBLI_BUILD_SHA="${MYBIBLI_BUILD_SHA}-rebuild-$(date +%s%N)"
    export MYBIBLI_BUILD_SHA
    docker compose -f "${COMPOSE_FILE}" build --no-cache mybibli
    docker compose -f "${COMPOSE_FILE}" up -d --force-recreate mybibli
    wait_for_app
    served="$(served_stamp)"
    if [[ "${served}" != "${MYBIBLI_BUILD_SHA}" ]]; then
        echo "error: after the rebuild the stack serves '${served:-none}', expected '${MYBIBLI_BUILD_SHA}'."
        exit 1
    fi
fi

echo "✓ E2E stack reset — app ready at ${HEALTH_URL%/health}, build ${served}"
