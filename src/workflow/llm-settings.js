// Shared by the star-added workflows.
import { listModels } from 'stargazers:llm/llm';

// APIs `respond` speaks, in the vocabulary of the Obelisk LLM integration's `obelisk_apis`.
const APIS = ['openai_chat', 'openai_responses', 'anthropic_messages'];
const DEFAULT_API = 'openai_chat';

// Sets `model` to the first one offered by the LLM endpoint. Unless the settings name an `api`,
// uses the model's first advertised supported API, else chat completions.
export function withModelAndApi(settingsJson) {
    let settings;
    try {
        settings = JSON.parse(settingsJson);
    } catch (e) {
        throw `LLM settings must be JSON: ${e.message}`;
    }
    if (settings.api && !APIS.includes(settings.api)) {
        throw `LLM settings name an unsupported api '${settings.api}', expected one of ${APIS.join(', ')}`;
    }
    const [model] = listModels();
    if (!model) throw 'The LLM endpoint offers no models';
    const advertised = model.apis.find((api) => APIS.includes(api));
    const api = settings.api ?? advertised ?? DEFAULT_API;
    const reason = settings.api ? 'from the LLM settings' : advertised ? 'advertised for it' : 'by default';
    console.log(`Using ${model.id}, the first model offered by the LLM endpoint, over ${api} ${reason}`);
    return JSON.stringify({ ...settings, model: model.id, api });
}
