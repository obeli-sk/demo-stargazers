import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { after, before, test } from 'node:test';
import listModels from '../list-models.js';
import respond from '../respond.js';

let mock;

before(async () => {
    const script = new URL('../../../../scripts/mock-openai-server.py', import.meta.url).pathname;
    mock = spawn('python3', [script, '0'], { stdio: ['ignore', 'pipe', 'inherit'] });
    const [line] = await once(mock.stdout, 'data');
    const port = String(line).match(/127\.0\.0\.1:(\d+)/)[1];
    process.env.LLM_BASE_URL = `http://127.0.0.1:${port}/v1`;
    process.env.LLM_API_KEY = 'mock';
});

after(() => mock.kill());

const settings = (api) => JSON.stringify({
    model: 'mock-model',
    api,
    messages: [{ role: 'system', content: 'Be brief.' }],
    max_tokens: 50,
});

test('chat completions', async () => {
    assert.equal(await respond('hello', settings('openai_chat')),
        'This is a mock chat completions response for testing, model mock-model. User asked about: hello');
});

test('defaults to chat completions', async () => {
    assert.match(await respond('hello', JSON.stringify({ model: 'mock-model', max_tokens: 50 })), /mock chat completions/);
});

test('responses over a stream, system messages as instructions', async () => {
    assert.equal(await respond('hello', settings('openai_responses')),
        'This is a mock responses response for testing, model mock-model. User asked about: hello (with instructions)');
});

test('anthropic messages, system messages as system, key as x-api-key', async () => {
    assert.equal(await respond('hello', settings('anthropic_messages')),
        'This is a mock messages response for testing, model mock-model. User asked about: hello (with system) (with x-api-key)');
});

test('unknown api', async () => {
    await assert.rejects(respond('hello', settings('future_api')), /Unsupported api 'future_api'/);
});

test('LLM_API replaces the advertised APIs', async () => {
    process.env.LLM_API = 'anthropic_messages';
    try {
        assert.deepEqual((await listModels()).map((m) => m.apis), [['anthropic_messages'], ['anthropic_messages']]);
        process.env.LLM_API = 'future_api';
        await assert.rejects(listModels(), /LLM_API must be one of/);
    } finally {
        delete process.env.LLM_API;
    }
    assert.deepEqual((await listModels())[0].apis, ['future_api', 'openai_responses', 'openai_chat']);
});
