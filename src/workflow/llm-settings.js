// Shared by the star-added workflows.
import { listModels } from 'stargazers:llm/llm';

// `respond` speaks only the chat completions API.
const API = 'openai_chat';

// Fills in a model when the settings do not name one: the first advertising chat completions,
// else the first offered by the LLM endpoint.
export function withModel(settingsJson) {
    let settings;
    try {
        settings = JSON.parse(settingsJson);
    } catch (e) {
        throw `LLM settings must be JSON: ${e.message}`;
    }
    if (settings.model) {
        console.log(`Using model ${settings.model} from the LLM settings`);
        return settingsJson;
    }
    const models = listModels();
    if (!models.length) throw 'The LLM endpoint offers no models';
    const compatible = models.find((model) => model.apis.includes(API));
    const model = (compatible ?? models[0]).id;
    console.log(compatible
        ? `LLM settings name no model, using ${model}, the first one advertising ${API}`
        : `LLM settings name no model and none advertises ${API}, using the first one, ${model}`);
    return JSON.stringify({ ...settings, model });
}
