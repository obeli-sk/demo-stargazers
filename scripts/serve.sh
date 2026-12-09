#!/usr/bin/env bash
# Usage: serve.sh APP_TOML DEPLOYMENT_TOML [SQL_APP_TOML]
# Runs Obelisk with the app's database served by `obelisknet-local sql`, which keeps it in the
# file that `obelisk cloud app db pull --sql` restores to. SQL_APP_TOML holds the migrations and
# defaults to APP_TOML. With LOCAL_SQL=false, DATABASE_URL names another libSQL server instead.
set -euo pipefail
APP_TOML=$1
DEPLOYMENT_TOML=$2
SQL_APP_TOML=${3:-$1}
LOCAL_SQL_URL=http://127.0.0.1:9198

if [[ ${LOCAL_SQL:-true} == false ]]; then
    : "${DATABASE_URL:?LOCAL_SQL=false needs DATABASE_URL}"
else
    if [[ -n ${DATABASE_URL:-} && $DATABASE_URL != "$LOCAL_SQL_URL" ]]; then
        echo "DATABASE_URL is $DATABASE_URL; set LOCAL_SQL=false to use it" >&2
        exit 1
    fi
    export DATABASE_URL=$LOCAL_SQL_URL
    if ! command -v obelisknet-local >/dev/null; then
        echo "obelisknet-local is not on PATH; install it or set LOCAL_SQL=false and DATABASE_URL" >&2
        exit 1
    fi
    obelisknet-local sql --app "$SQL_APP_TOML" --listen "${LOCAL_SQL_URL#http://}" &
    sql=$!
    trap 'kill $sql 2>/dev/null; wait $sql' EXIT
    SECONDS=0
    until curl -sf "$DATABASE_URL/health" >/dev/null; do
        if ! kill -0 $sql 2>/dev/null || [[ $SECONDS -ge 10 ]]; then
            echo "obelisknet-local sql failed to start" >&2
            exit 1
        fi
        sleep 0.2
    done
fi
obelisk server run --dev --app-config "$APP_TOML" --deployment "$DEPLOYMENT_TOML"
