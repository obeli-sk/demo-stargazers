# JavaScript components are loaded by Obelisk directly, without a build step. The database and
# the LLM integration are served by `obelisknet-local serve` unless LOCAL_INTEGRATIONS=false.
serve:
	./scripts/with-integrations.sh obelisk server run --dev --app-config ./app.toml --deployment ./deployment.toml

# app.toml allowed_host rules need real URLs even with --allow-unavailable-runtime-config;
# placeholders stand in for the ones that are not set.
verify:
	LLM_BASE_URL="${LLM_BASE_URL:-https://llm.invalid/v1}" DATABASE_URL="${DATABASE_URL:-https://db.invalid}" \
	obelisk server verify --dev --allow-unavailable-runtime-config --app-config ./app.toml --deployment ./deployment.toml

test-unit:
	node --test src/activity/llm/test/*.test.mjs

test-e2e:
	./scripts/test-e2e.sh ./deployment.toml
