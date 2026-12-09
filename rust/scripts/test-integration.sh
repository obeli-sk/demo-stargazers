#!/usr/bin/env bash

set -exuo pipefail
cd "$(dirname "$0")/.."
ROOT=..

MOCK_OPENAI_PORT=18080
SQL_PORT=18081
MOCK_GITHUB_PORT=18082
LLM_PORT=18083
MOCK_OPENAI_PID=""
SQL_PID=""
SQL_DIR="$(mktemp -d)"
MOCK_GITHUB_PID=""

cleanup() {
    for mock_pid in "$MOCK_OPENAI_PID" "$SQL_PID" "$MOCK_GITHUB_PID"; do
        if [[ -n "$mock_pid" ]]; then
            kill "$mock_pid" 2>/dev/null || true
        fi
    done
    rm -rf "$SQL_DIR"
}
trap cleanup EXIT

export TEST_LLM_BASE_URL="http://127.0.0.1:$LLM_PORT/v1"
export TEST_DATABASE_URL="http://127.0.0.1:$SQL_PORT"
export TEST_GITHUB_TOKEN_STARGAZERS="mock-token-for-testing"
export TEST_GITHUB_API_BASE_URL="http://127.0.0.1:$MOCK_GITHUB_PORT"
export TEST_GITHUB_LOGIN="test-stargazer"

python3 "$ROOT/scripts/mock-openai-server.py" "$MOCK_OPENAI_PORT" &
MOCK_OPENAI_PID=$!
python3 "$ROOT/scripts/mock-github-server.py" "$MOCK_GITHUB_PORT" &
MOCK_GITHUB_PID=$!

SECONDS=0
until curl -sf -X POST "http://127.0.0.1:$MOCK_OPENAI_PORT/v1/chat/completions" -d '{}' >/dev/null \
    && curl -sf -X POST "$TEST_GITHUB_API_BASE_URL/graphql" \
        -H 'Content-Type: application/json' -d '{}' >/dev/null; do
    if [[ $SECONDS -ge 5 ]]; then
        echo "Mock services failed to start"
        exit 1
    fi
    sleep 0.5
done
# The integrations as in the cloud: a fresh database, migrated by the service, and the LLM
# integration in front of the mock.
unset OBELISKNET_LOCAL_LLM_API_KEY OBELISKNET_LOCAL_LLM_DEFAULT_MODEL OBELISKNET_LOCAL_LLM_API_RULES
OBELISKNET_LOCAL_SQL_LISTEN="127.0.0.1:$SQL_PORT" OBELISKNET_LOCAL_SQL_DB="$SQL_DIR/app.sqlite" \
    OBELISKNET_LOCAL_LLM_LISTEN="127.0.0.1:$LLM_PORT" OBELISKNET_LOCAL_LLM_BASE_URL="http://127.0.0.1:$MOCK_OPENAI_PORT/v1" \
    "${OBELISKNET_LOCAL:-obelisknet-local}" serve --app "$ROOT/app.toml" &
SQL_PID=$!
SECONDS=0
until curl -sf "$TEST_DATABASE_URL/health" >/dev/null && curl -sf "$TEST_LLM_BASE_URL/models" >/dev/null; do
    if ! kill -0 "$SQL_PID" 2>/dev/null || [[ $SECONDS -ge 10 ]]; then
        echo "obelisknet-local serve failed to start"
        exit 1
    fi
    sleep 0.2
done

(
cd activity/github
cargo nextest run -- --ignored
)
(
cd activity/db
cargo nextest run --test-threads=1 -- --ignored
)
(
cd activity/llm
cargo nextest run -- --ignored
)
