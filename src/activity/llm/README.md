# LLM activity

Activities calling an LLM endpoint, with signatures declared in [deployment.toml](../../../deployment.toml).

* `respond` sends the prompt over the API named by the settings' `api` and responds with the generated text:
  * `openai_chat` (default): OpenAI Chat Completions, `<LLM_BASE_URL>/chat/completions`.
  * `openai_responses`: OpenAI Responses, `<LLM_BASE_URL>/responses`, stateless (`store: false`) and streamed.
    System messages become `instructions`.
  * `anthropic_messages`: Anthropic Messages, `<LLM_BASE_URL>/messages`. System messages become `system`.
* `list-models` returns the models from `<LLM_BASE_URL>/models` as `{id, apis}`. `apis` lists the APIs
  the Obelisk Cloud LLM integration advertises in `obelisk_apis`, preferred first, and is empty for other
  endpoints. Unless the settings name them, the workflow picks the first model advertising a supported API
  (else the first model) and that model's first supported API (else `openai_chat`).

## Prerequisites
In the cloud `LLM_BASE_URL` points to the LLM integration, which authenticates the requests,
no key is needed.

Locally the endpoint defaults to `https://api.openai.com/v1`; another endpoint must include its version path too. Create an [OpenAI API key](https://platform.openai.com/api-keys)
with the write permission for `/v1/chat/completions`:
```sh
export LLM_API_KEY="..."
# export LLM_BASE_URL="..." # another endpoint, e.g. one with the Responses or Messages API
```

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
curl -X POST "${LLM_BASE_URL:-https://api.openai.com/v1}/chat/completions" \
-H "Authorization: Bearer ${LLM_API_KEY}" \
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
