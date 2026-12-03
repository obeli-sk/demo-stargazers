// JavaScript implementation of stargazers:llm/llm.list-models
// Returns the models offered by the OpenAI-compatible endpoint, in its order, with the APIs
// the Obelisk Cloud LLM integration advertises for each (`obelisk_apis`, empty elsewhere).
// A non-empty LLM_API replaces the advertised APIs of every model.
import { APIS, anthropicHeaders, authHeaders, baseUrlFromEnv } from './respond.js';

export default async function listModels() {
    const api = process.env['LLM_API'];
    if (api && !APIS.includes(api)) throw `LLM_API must be one of ${APIS.join(', ')}, got '${api}'`;
    let response;
    try {
        const headers = { ...authHeaders(), ...(api === 'anthropic_messages' ? anthropicHeaders() : {}) };
        response = await fetch(`${baseUrlFromEnv()}/models`, { headers });
    } catch (e) {
        throw `Network error: ${e.message}`;
    }
    if (!response.ok) {
        const text = await response.text();
        throw `API Error: ${response.status} - ${response.statusText}. Details: ${text}`;
    }
    const { data } = await response.json();
    if (!Array.isArray(data)) throw 'Model list has no `data` array';
    return data
        .filter((model) => typeof model?.id === 'string')
        .map((model) => ({
            id: model.id,
            apis: api ? [api] : advertisedApis(model),
        }));
}

function advertisedApis(model) {
    return Array.isArray(model.obelisk_apis) ? model.obelisk_apis.filter((api) => typeof api === 'string') : [];
}
