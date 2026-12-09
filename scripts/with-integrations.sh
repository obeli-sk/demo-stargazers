#!/usr/bin/env bash
# Usage: with-integrations.sh COMMAND [ARGS...]
# Runs COMMAND next to `obelisknet-local serve`, which serves app.toml's integrations as the cloud
# does: the app's database (migrations applied at start and whenever they change) and the LLM
# integration in front of OBELISKNET_LOCAL_LLM_BASE_URL. OBELISKNET_LOCAL_SQL_LISTEN (default 127.0.0.1:9198),
# OBELISKNET_LOCAL_LLM_LISTEN (127.0.0.1:9190) and OBELISKNET_LOCAL_SQL_DB (default: where
# `obelisk cloud app db pull --sql` restores the app's database) move them, and DATABASE_URL and
# LLM_BASE_URL follow. With LOCAL_INTEGRATIONS=false, COMMAND runs alone against the URLs already
# set. APP_CONFIG (default: the repository's app.toml) names the file obelisknet-local reads.
set -euo pipefail
APP_CONFIG=${APP_CONFIG:-$(dirname "$0")/../app.toml}

if [[ ${LOCAL_INTEGRATIONS:-true} == false ]]; then
    : "${DATABASE_URL:?LOCAL_INTEGRATIONS=false needs DATABASE_URL}"
    : "${LLM_BASE_URL:?LOCAL_INTEGRATIONS=false needs LLM_BASE_URL}"
    exec "$@"
fi
export OBELISKNET_LOCAL_SQL_LISTEN=${OBELISKNET_LOCAL_SQL_LISTEN:-127.0.0.1:9198}
export OBELISKNET_LOCAL_LLM_LISTEN=${OBELISKNET_LOCAL_LLM_LISTEN:-127.0.0.1:9190}
export DATABASE_URL=http://$OBELISKNET_LOCAL_SQL_LISTEN
export LLM_BASE_URL=http://$OBELISKNET_LOCAL_LLM_LISTEN/v1
OBELISKNET_LOCAL=${OBELISKNET_LOCAL:-obelisknet-local}
if ! command -v "$OBELISKNET_LOCAL" >/dev/null; then
    echo "$OBELISKNET_LOCAL is not on PATH; install it, or set LOCAL_INTEGRATIONS=false and the URLs" >&2
    exit 1
fi
"$OBELISKNET_LOCAL" serve --app "$APP_CONFIG" &
integrations=$!
command_pid=""
cleanup() {
    if [[ -n $command_pid ]]; then
        kill "$command_pid" 2>/dev/null || true
        wait "$command_pid" 2>/dev/null || true
    fi
    kill "$integrations" 2>/dev/null || true
    wait "$integrations" 2>/dev/null || true
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
SECONDS=0
for listen in "$OBELISKNET_LOCAL_SQL_LISTEN" "$OBELISKNET_LOCAL_LLM_LISTEN"; do
    until (exec 3<>"/dev/tcp/${listen%:*}/${listen##*:}") 2>/dev/null; do
        if ! kill -0 "$integrations" 2>/dev/null || [[ $SECONDS -ge 10 ]]; then
            echo "obelisknet-local serve failed to start" >&2
            exit 1
        fi
        sleep 0.2
    done
done
"$@" &
command_pid=$!
status=0
wait "$command_pid" || status=$?
command_pid=""
exit "$status"
