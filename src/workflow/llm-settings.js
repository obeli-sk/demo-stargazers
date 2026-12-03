// Shared by the star-added workflows.
import { listModels } from 'stargazers:llm/llm';

// APIs `respond` speaks, in the vocabulary of the Obelisk LLM integration's `obelisk_apis`.
const APIS = ['openai_chat', 'openai_responses', 'anthropic_messages'];
const DEFAULT_API = 'openai_chat';

// Fills in `model` and `api` unless the settings name them. Without a model, the first one
// advertising a supported API is used, else the first one offered by the LLM endpoint.
// Without an API, the model's first advertised supported API is used, else chat completions.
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
    if (settings.model && settings.api) {
        console.log(`Using model ${settings.model} over ${settings.api} from the LLM settings`);
        return settingsJson;
    }
    const models = listModels();
    let model;
    if (settings.model) {
        model = models.find((m) => m.id === settings.model) ?? { id: settings.model, apis: [] };
        console.log(`Using model ${model.id} from the LLM settings`);
    } else {
        if (!models.length) throw 'The LLM endpoint offers no models';
        const compatible = models.find((m) => m.apis.some((api) => APIS.includes(api)));
        model = compatible ?? models[0];
        console.log(compatible
            ? `LLM settings name no model, using ${model.id}, the first one advertising a supported API`
            : `LLM settings name no model and none advertises a supported API, using the first one, ${model.id}`);
    }
    const advertised = model.apis.find((api) => APIS.includes(api));
    const api = settings.api ?? advertised ?? DEFAULT_API;
    console.log(settings.api
        ? `Using ${api} from the LLM settings`
        : advertised ? `Using ${api}, the first supported API advertised for ${model.id}` : `Using the default ${api}`);
    return JSON.stringify({ ...settings, model: model.id, api });
}
