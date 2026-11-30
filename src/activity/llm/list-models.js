// JavaScript implementation of stargazers:llm/llm.list-models
// Returns the models offered by the OpenAI-compatible endpoint, in its order, with the APIs
// the Obelisk Cloud LLM integration advertises for each (`obelisk_apis`, empty elsewhere).
import { authHeaders, baseUrlFromEnv } from './respond.js';

export default async function listModels() {
    let response;
    try {
        response = await fetch(`${baseUrlFromEnv()}/v1/models`, { headers: authHeaders() });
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
            apis: Array.isArray(model.obelisk_apis) ? model.obelisk_apis.filter((api) => typeof api === 'string') : [],
        }));
}
