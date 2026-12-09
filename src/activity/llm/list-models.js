// JavaScript implementation of stargazers:llm/llm.list-models
// Returns the models offered by the LLM integration, in its order, with the APIs it advertises
// for each (`obelisk_apis`).
import { baseUrlFromEnv } from './respond.js';

export default async function listModels() {
    let response;
    try {
        response = await fetch(`${baseUrlFromEnv()}/models`);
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
        .map((model) => ({ id: model.id, apis: advertisedApis(model) }));
}

function advertisedApis(model) {
    return Array.isArray(model.obelisk_apis) ? model.obelisk_apis.filter((api) => typeof api === 'string') : [];
}
