# Database activities

Persist stargazers and the LLM settings in a SQL database over the
[libSQL Remote Protocol](https://docs.turso.tech/sdk/http/reference), one file per exported function;
the signatures are declared in [deployment.toml](../../../deployment.toml).

## Prerequisites
`DATABASE_URL` points at the database. In the cloud it is the app's `sql` integration. Locally
`just serve` runs `obelisknet-local sql`, which serves a file on `http://127.0.0.1:9198`. A Turso
Cloud database instead also needs a token with read and write permission:
```sh
export LOCAL_SQL=false
export DATABASE_URL="https://[databaseName]-[organizationSlug].turso.io"
export TURSO_TOKEN="..."
```

## Schema migrations
The [migrations](./migrations/) use the format of [refinery](https://github.com/rust-db/refinery)
and are declared in `app.toml` (`migrations = { dir = "..." }`). The cloud applies them before the
app starts and `obelisknet-local sql` when it starts or a migration changes. Both keep refinery's
`refinery_schema_history` table, so the [Rust implementation](../../../rust/activity/db/), which
embeds the same files, can migrate the same database.

To add a migration, create the next `V{version}__{name}.sql` file and bump the `params` of the
Rust deployment's migration cron. Applied migrations must never be edited, as their checksums are verified.

## LLM settings
`get-settings-json` reads the settings passed to the [LLM activity](../llm/): messages prepended to
the user prompt and `max_tokens`. The workflow fills in the first model the LLM endpoint offers
(`<LLM_BASE_URL>/models`) and its API, replacing any `model` or `api` in the settings. The
`V3__default_llm_settings` migration stores a basic prompt. To change it, run a statement such as
the following in the Studio (`/studio/` of the SQL service) or with [curl](#ad-hoc-querying-using-curl):
```sql
UPDATE llm SET settings = json_set(settings, '$.max_tokens', 300) WHERE id = 1
```

## Running the activities
```sh
# in repo root
just serve
```
In another terminal:
```sh
export OBELISK_API_TOKEN="..." # API startup token printed by `server run --dev`
obelisk execution submit --follow stargazers:db/llm.get-settings-json '[]'
obelisk execution submit --follow stargazers:db/user.list-stargazers '[5, null, "descending"]'
```

### Ad-hoc querying using curl
```sh
curl -X POST "${DATABASE_URL}/v2/pipeline" \
-H "Content-Type: application/json" \
-d '{
  "requests": [
    { "type": "execute", "stmt": { "sql": "SELECT * FROM users" } },
    { "type": "close" }
  ]
}'
```
