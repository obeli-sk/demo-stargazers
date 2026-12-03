# JavaScript components are loaded by Obelisk directly, without a build step.
serve:
	obelisk server run --dev --app-config ./app.toml --deployment ./deployment.toml

# Applies pending migrations to the database at TURSO_LOCATION.
migrate:
	node src/activity/db/migrate/migrate.mjs

# app.toml allowed_host rules need real URLs even with --allow-unavailable-runtime-config;
# placeholders stand in for the ones that are not set.
verify:
	LLM_BASE_URL="${LLM_BASE_URL:-https://llm.invalid/v1}" TURSO_LOCATION="${TURSO_LOCATION:-https://db.invalid}" \
	obelisk server verify --dev --skip-db --allow-unavailable-runtime-config --app-config ./app.toml --deployment ./deployment.toml

test-unit:
	node --test src/activity/db/migrate/test/*.test.mjs src/activity/llm/test/*.test.mjs

test-e2e:
	./scripts/test-e2e.sh ./deployment.toml
