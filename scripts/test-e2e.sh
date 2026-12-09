#!/usr/bin/env bash

# Usage: test-e2e.sh [path-to-deployment.toml], relative to the repository root
# This script starts Obelisk,
# sends a "star-added" HTTP request to the webhook endpoint,
# waits for the scheduled execution to complete,
# and verifies that the user is stored in the database along with the generated description.
#
# GitHub is exercised against the real service, so the following must be set
# in the environment:
#   GITHUB_TOKEN_STARGAZERS, TEST_GITHUB_LOGIN
# `obelisknet-local serve` provides the integrations as in the cloud: a fresh database, migrated
# as declared in app.toml, and the LLM integration. OBELISKNET_LOCAL overrides the binary.
# The LLM is the only paid dependency, so the integration always fronts a mock. The workflow uses
# the first listed model over its first supported API, by the rules below the Responses API.

set -exo pipefail
cd "$(dirname "$0")/.."

DEPLOYMENT_TOML="${1:-deployment.toml}"
STAR_ACCOUNT="someghaccount"
STAR_REPO="someghrepo"
MOCK_OPENAI_PORT=18080
MOCK_OPENAI_PID=""
SQL_PORT=18081
LLM_PORT=18083
SQL_DIR="$(mktemp -d)"
PID=""
APP_TOML="$(mktemp)"
cp ./app.toml "$APP_TOML"
OBELISK_DIR="$(mktemp -d)"
SERVER_TOML="$OBELISK_DIR/server.toml"
echo "database.sqlite.directory = \"$OBELISK_DIR/sqlite\"" > "$SERVER_TOML"
# The stargazers page on the internal server accepts the API token.
echo "http_server.internal.api_auth = true" >> "$SERVER_TOML"

export OBELISK_API_TOKEN=$(obelisk generate token --json | python3 -c 'import json, sys; print(json.load(sys.stdin)["token"])')
export GITHUB_WEBHOOK_SECRET="It's a Secret to Everybody"

for var in GITHUB_TOKEN_STARGAZERS TEST_GITHUB_LOGIN; do
    if [[ -z "${!var:-}" ]]; then
        echo "Error: $var must be set; end-to-end tests run against the real service" >&2
        exit 1
    fi
done

# The integrations listen on their own ports, so a dev `just serve` can keep running.
unset LOCAL_INTEGRATIONS OBELISKNET_LOCAL_LLM_API_KEY OBELISKNET_LOCAL_LLM_DEFAULT_MODEL
export OBELISKNET_LOCAL_SQL_LISTEN="127.0.0.1:$SQL_PORT" OBELISKNET_LOCAL_SQL_DB="$SQL_DIR/app.sqlite"
export OBELISKNET_LOCAL_LLM_LISTEN="127.0.0.1:$LLM_PORT"
# The LLM is the only paid service, so always point it at the local mock.
export OBELISKNET_LOCAL_LLM_BASE_URL="http://127.0.0.1:$MOCK_OPENAI_PORT/v1"
export OBELISKNET_LOCAL_LLM_API_RULES='[{"api":"openai_responses","pattern":"^mock-model$"},{"api":"openai_chat","pattern":".*"}]'
# Set by with-integrations.sh too; `server verify` needs them first.
export DATABASE_URL="http://$OBELISKNET_LOCAL_SQL_LISTEN"
export LLM_BASE_URL="http://$OBELISKNET_LOCAL_LLM_LISTEN/v1"

cleanup() {
    if [[ -n "$PID" ]]; then
        # SIGTERM, as a background job ignores SIGINT; with-integrations.sh stops Obelisk and the integrations.
        echo "Sending SIGTERM to process $PID..."
        kill -TERM "$PID" 2>/dev/null || true
    fi

    # Wait up to 5 seconds for the process to exit
    SECONDS=0
    while [[ -n "$PID" ]] && kill -0 "$PID" 2>/dev/null; do
        if [[ $SECONDS -ge 5 ]]; then
            echo "Cleanup timeout reached. Sending SIGKILL to process $PID..."
            kill -SIGKILL "$PID" 2>/dev/null || true
            break
        fi
        sleep 1
    done

    if [[ -n "$MOCK_OPENAI_PID" ]]; then
        kill "$MOCK_OPENAI_PID" 2>/dev/null || true
    fi

    rm -f "$APP_TOML"
    rm -rf "$SQL_DIR" "$OBELISK_DIR"
}

trap cleanup EXIT

python3 ./scripts/mock-openai-server.py "$MOCK_OPENAI_PORT" &
MOCK_OPENAI_PID=$!

SECONDS=0
until curl -sf -X POST "$OBELISKNET_LOCAL_LLM_BASE_URL/chat/completions" -d '{}' >/dev/null; do
    if [[ $SECONDS -ge 5 ]]; then
        echo "Mock OpenAI server failed to start"
        exit 1
    fi
    sleep 0.5
done

# The checked-in name is a placeholder that every user replaces.
obelisk generate app-name --update-app-config "$APP_TOML" >/dev/null
# Approve this build's exposure digests in the temporary app policy.
obelisk server verify --skip-db --fix --server-config "$SERVER_TOML" --app-config "$APP_TOML" --deployment "$DEPLOYMENT_TOML"
APP_CONFIG=./app.toml ./scripts/with-integrations.sh \
    obelisk server run --server-config "$SERVER_TOML" --app-config "$APP_TOML" --deployment "$DEPLOYMENT_TOML" &
PID=$!

# Wait for obelisk to start responding
SECONDS=0
while ! obelisk component list 2>/dev/null; do
    if [[ $SECONDS -ge 10 ]]; then
        echo "Timeout reached"
        exit 1
    fi
    sleep 1
done

list_stargazers() {
    curl --fail -H "Accept: application/json" -H "Authorization: Bearer $OBELISK_API_TOKEN" \
        "http://127.0.0.1:9091/${STAR_ACCOUNT}/${STAR_REPO}"
}

dump_executions() {
    while read -r execution_id _; do
        obelisk execution result "$execution_id" || true
        obelisk execution logs --level trace "$execution_id" || true
    done < <(obelisk execution list --show-derived 2>&1)
}

# GitHub pings a newly created webhook.
PING='{"zen":"Keep it logically awesome.","hook_id":1}'
PING_SIGNATURE="sha256=$(echo -n "$PING" | openssl dgst -sha256 -hmac "$GITHUB_WEBHOOK_SECRET" | cut -d ' ' -f2)"
curl --fail -X POST http://127.0.0.1:9090 -H "X-GitHub-Event: ping" \
    -H "X-Hub-Signature-256: $PING_SIGNATURE" -d "$PING"

# Make sure this repo has no stars
if ! JSON=$(list_stargazers); then
    dump_executions
    exit 1
fi
if [[ "$JSON" != "[]" ]]; then
    echo "The repo ${STAR_ACCOUNT}/${STAR_REPO} already has star gazers"
    exit 1
fi

PAYLOAD='{
    "action": "created",
    "sender": {
        "login": "'${TEST_GITHUB_LOGIN}'"
    },
    "repository": {
        "owner": {
            "login": "'${STAR_ACCOUNT}'"
        },
        "name": "'${STAR_REPO}'"
    }
}'

SIGNATURE=$(echo -n "$PAYLOAD" | openssl dgst -sha256 -hmac "$GITHUB_WEBHOOK_SECRET" | cut -d ' ' -f2)
SIGNATURE="sha256=$SIGNATURE"

# Send the webhook event
EXECUTION_ID=$(curl --fail -X POST http://127.0.0.1:9090 \
-H "X-GitHub-Event: star" -H "X-Hub-Signature-256:$SIGNATURE" \
-d "$PAYLOAD" -i | grep -i "execution-id" | cut -d ' ' -f2- | tr -d '\r')

# Wait until the scheduled execution of the workflow finishes.
obelisk execution status --follow $EXECUTION_ID

# Get the first and only user back from the database.
if ! JSON=$(list_stargazers); then
    dump_executions
    exit 1
fi
LOGIN=$(python3 -c 'import json, sys; [user] = json.load(sys.stdin); print(user["login"])' <<< "$JSON")
if [[ "$LOGIN" != ${TEST_GITHUB_LOGIN} ]]; then
    echo "Error: First stargazer should be '${TEST_GITHUB_LOGIN}', got '$LOGIN'" >&2
    exit 1
fi
DESCRIPTION=$(python3 -c 'import json, sys; value = json.load(sys.stdin)[0]["description"]; print("null" if value is None else value)' <<< "$JSON")

if [ "$DESCRIPTION" == "null" ]; then
  echo "Error: description is null" >&2
  exit 1
else
  echo "Description: $DESCRIPTION"
fi

echo "End to end test succeeded."
