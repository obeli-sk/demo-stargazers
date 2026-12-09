# LLM activity

Activities calling the LLM integration, with signatures declared in [deployment.toml](../../../deployment.toml).

* `respond` sends the prompt over the API named by the settings' `api`, filled in by the workflow, and
  responds with the generated text:
  * `openai_chat` (default): OpenAI Chat Completions, `<LLM_BASE_URL>/chat/completions`.
  * `openai_responses`: OpenAI Responses, `<LLM_BASE_URL>/responses`, stateless (`store: false`) and streamed.
    System messages become `instructions`.
  * `anthropic_messages`: Anthropic Messages, `<LLM_BASE_URL>/messages`. System messages become `system`.
* `list-models` returns the models from `<LLM_BASE_URL>/models` as `{id, apis}`. `apis` lists the APIs
  the integration advertises in `obelisk_apis`, preferred first. The workflow uses the first model over
  its first supported API, else `openai_chat`.

## Prerequisites
`LLM_BASE_URL` points to the LLM integration, which authenticates the requests, so the activities
send no key. In the cloud it is the account's `llm` integration. Locally `just serve` runs
`obelisknet-local serve`, whose integration on `http://127.0.0.1:9190/v1` fronts the endpoint
named by `OBELISKNET_LOCAL_LLM_BASE_URL`, including its version path, with the key in
`OBELISKNET_LOCAL_LLM_API_KEY`. For OpenAI, create an [OpenAI API key](https://platform.openai.com/api-keys)
with the write permission for `/v1/chat/completions`:
```sh
export OBELISKNET_LOCAL_LLM_BASE_URL="https://api.openai.com/v1"
export OBELISKNET_LOCAL_LLM_API_KEY="..."
```
`OBELISKNET_LOCAL_LLM_API_RULES` changes the APIs the integration advertises for each model, see
`obelisknet-local serve --help`.

## Configuration
The second argument of `respond` is `settings-json`, a JSON-encoded object with
`model`, `api`, optional `messages` prepended to the user prompt (e.g. a system message) and `max_tokens`.
The workflows read it from the database, see [LLM settings](../db/README.md#llm-settings).

## Running the activity
```sh
# in repo root
just serve
```
In another terminal:
```sh
export OBELISK_API_TOKEN="..." # API startup token printed by `server run --dev`
obelisk execution submit --follow stargazers:llm/llm.list-models '[]'
obelisk execution submit --follow stargazers:llm/llm.respond \
    '["Tell me about Rust programming", "{\"model\": \"gpt-4o-mini\", \"api\": \"openai_responses\", \"max_tokens\": 50}"]'
```

### Ad-hoc query using curl
```sh
curl -X POST "http://127.0.0.1:9190/v1/chat/completions" \
-H "Content-Type: application/json" \
-d '{
    "messages": [
        { "role": "system", "content": "You are a helpful assistant" },
        { "role": "user", "content": "Tell me about Rust programming." }
    ],
    "model": "gpt-4o-mini",
    "max_tokens": 200
}'
```
