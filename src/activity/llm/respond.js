// JavaScript implementation of stargazers:llm/llm.respond
// Speaks the API named by `settings.api`: `openai_chat` (default), `openai_responses` or `anthropic_messages`.
export const APIS = ['openai_chat', 'openai_responses', 'anthropic_messages'];
const DEFAULT_MAX_TOKENS = 1024;

export default async function respond(userPrompt, settingsString) {
    let settings;
    try {
        settings = JSON.parse(settingsString);
    } catch (e) {
        throw `'settings_json' must be parseable: ${e.message}`;
    }
    const api = settings.api || 'openai_chat';
    const messages = [
        ...(settings.messages || []),
        { role: 'user', content: userPrompt },
    ];
    if (api === 'openai_chat') return chatCompletions(settings, messages);
    if (api === 'openai_responses') return responses(settings, messages);
    if (api === 'anthropic_messages') return anthropicMessages(settings, messages);
    throw `Unsupported api '${api}', expected one of ${APIS.join(', ')}`;
}

async function chatCompletions(settings, messages) {
    const data = JSON.parse(await post('/chat/completions', {}, {
        model: settings.model,
        messages,
        max_tokens: settings.max_tokens,
    }));
    const content = data.choices?.[0]?.message?.content;
    if (typeof content === 'string') return content;
    throw 'No response content from the LLM or choices array is malformed.';
}

// System messages become `instructions`. The call is stateless (`store: false`) and streamed,
// as some gateways require.
async function responses(settings, messages) {
    const body = {
        model: settings.model,
        input: messages.filter((m) => m.role !== 'system'),
        store: false,
        stream: true,
    };
    const instructions = systemText(messages);
    if (instructions) body.instructions = instructions;
    if (settings.max_tokens) body.max_output_tokens = settings.max_tokens;
    const text = await post('/responses', { 'Accept': 'text/event-stream' }, body);
    return outputText(parseResponsesStream(text));
}

// Collects the finished output items; the terminal event's `output` is the fallback, as some
// gateways leave it empty.
function parseResponsesStream(text) {
    const items = [];
    let terminal = null;
    for (const line of text.split('\n')) {
        const payload = line.trim().startsWith('data:') ? line.trim().slice(5).trim() : '';
        let event = null;
        try {
            event = payload && payload !== '[DONE]' ? JSON.parse(payload) : null;
        } catch (_) {}
        if (event?.type === 'response.output_item.done' && event.item) items.push(event.item);
        else if (['response.completed', 'response.incomplete', 'response.failed'].includes(event?.type)) {
            terminal = event.response || {};
        }
    }
    if (terminal?.status === 'failed') throw `LLM response failed: ${JSON.stringify(terminal.error || {})}`;
    const output = items.length ? items : (terminal?.output || []);
    if (!terminal && !output.length) throw `LLM stream had no response event: ${text.slice(0, 500)}`;
    return output;
}

function outputText(output) {
    const text = output
        .filter((item) => item.type === 'message')
        .flatMap((item) => item.content || [])
        .filter((part) => part.type === 'output_text')
        .map((part) => part.text)
        .join('');
    if (text) return text;
    throw 'No output text in the LLM response.';
}

async function anthropicMessages(settings, messages) {
    const body = {
        model: settings.model,
        max_tokens: settings.max_tokens || DEFAULT_MAX_TOKENS,
        messages: messages.filter((m) => m.role !== 'system'),
    };
    const system = systemText(messages);
    if (system) body.system = system;
    const data = JSON.parse(await post('/messages', anthropicHeaders(), body));
    const text = (data.content || [])
        .filter((block) => block.type === 'text')
        .map((block) => block.text)
        .join('');
    if (text) return text;
    throw 'No text content in the LLM response.';
}

// Anthropic's own API authenticates with x-api-key, gateways with the bearer token.
export function anthropicHeaders() {
    const apiKey = process.env['LLM_API_KEY'];
    return { 'anthropic-version': '2023-06-01', ...(apiKey ? { 'x-api-key': apiKey } : {}) };
}

function systemText(messages) {
    return messages.filter((m) => m.role === 'system').map((m) => m.content).join('\n\n');
}

async function post(path, extraHeaders, body) {
    let response;
    try {
        response = await fetch(`${baseUrlFromEnv()}${path}`, {
            method: 'POST',
            headers: { ...authHeaders(), 'Content-Type': 'application/json', ...extraHeaders },
            body: JSON.stringify(body),
        });
    } catch (e) {
        throw `Network error: ${e.message}`;
    }
    const text = await response.text();
    if (!response.ok) {
        throw `API Error: ${response.status} - ${response.statusText}. Details: ${text}`;
    }
    return text;
}

export function baseUrlFromEnv() {
    const value = process.env['LLM_BASE_URL'];
    if (!value) throw 'LLM_BASE_URL is not defined';
    return value.replace(/\/+$/, '');
}

// The cloud LLM integration authenticates requests itself, so the key is optional.
export function authHeaders() {
    const apiKey = process.env['LLM_API_KEY'];
    return apiKey ? { 'Authorization': `Bearer ${apiKey}` } : {};
}
