use generated::export;
use generated::exports::stargazers::llm::llm::{self, Guest};
use serde::{Deserialize, Serialize};
use std::env;
use wstd::{
    http::{Body, Client, Method, Request, StatusCode},
    runtime::block_on,
};

const ENV_LLM_API_KEY: &str = "LLM_API_KEY";
const ENV_LLM_BASE_URL: &str = "LLM_BASE_URL";
const ENV_LLM_API: &str = "LLM_API";

mod generated {
    #![allow(clippy::empty_line_after_outer_attr)]
    include!(concat!(env!("OUT_DIR"), "/root.rs"));
}

struct Component;
export!(Component with_types_in generated);

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
    System,
}

#[derive(Serialize, Deserialize)]
struct Message {
    role: Role,
    content: String,
}

/// APIs `respond` speaks, in the vocabulary of the Obelisk LLM integration's `obelisk_apis`.
#[derive(Serialize, Deserialize, Default, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Api {
    #[default]
    OpenaiChat,
    OpenaiResponses,
    AnthropicMessages,
}

#[derive(Serialize, Deserialize)]
struct Settings {
    model: String,
    #[serde(default)]
    api: Api,
    #[serde(default)]
    messages: Vec<Message>,
    max_tokens: usize,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: ChoiceMessage,
}

#[derive(Deserialize)]
struct ChoiceMessage {
    content: String,
}

#[derive(Deserialize)]
struct ContentBlock {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: String,
}

#[derive(Deserialize)]
struct AnthropicResponse {
    content: Vec<ContentBlock>,
}

#[derive(Deserialize)]
struct OutputItem {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    content: Vec<ContentBlock>,
}

#[derive(Deserialize, Default)]
struct ResponseObject {
    #[serde(default)]
    status: String,
    #[serde(default)]
    output: Vec<OutputItem>,
    #[serde(default)]
    error: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct StreamEvent {
    #[serde(rename = "type")]
    kind: String,
    item: Option<OutputItem>,
    response: Option<ResponseObject>,
}

#[derive(Deserialize)]
struct ModelList {
    data: Vec<Model>,
}

#[derive(Deserialize)]
struct Model {
    id: String,
    #[serde(default)]
    obelisk_apis: Vec<String>,
}

fn base_url() -> Result<String, String> {
    env::var(ENV_LLM_BASE_URL)
        .ok()
        .filter(|url| !url.is_empty())
        .map(|url| url.trim_end_matches('/').to_string())
        .ok_or_else(|| format!("{ENV_LLM_BASE_URL} is not defined"))
}

fn request_builder() -> wstd::http::request::Builder {
    // The cloud LLM integration authenticates requests itself, so the key is optional.
    match env::var(ENV_LLM_API_KEY) {
        Ok(api_key) => Request::builder().header("Authorization", format!("Bearer {api_key}")),
        Err(_) => Request::builder(),
    }
}

/// A non-empty LLM_API replaces the advertised APIs of every model.
fn configured_api() -> Result<Option<String>, String> {
    let Some(api) = env::var(ENV_LLM_API).ok().filter(|api| !api.is_empty()) else {
        return Ok(None);
    };
    serde_json::from_value::<Api>(serde_json::Value::String(api.clone())).map_err(|_| {
        format!("{ENV_LLM_API} must be one of openai_chat, openai_responses, anthropic_messages, got '{api}'")
    })?;
    Ok(Some(api))
}

async fn list_models() -> Result<Vec<llm::Model>, String> {
    let api = configured_api()?;
    let mut req = request_builder();
    if api.as_deref() == Some("anthropic_messages") {
        for (name, value) in anthropic_headers() {
            req = req.header(name, value);
        }
    }
    let req = req
        .method(Method::GET)
        .uri(format!("{}/models", base_url()?))
        .body(Body::empty())
        .map_err(|err| format!("cannot create the request - {err:?}"))?;
    let resp = Client::new()
        .send(req)
        .await
        .map_err(|err| format!("cannot send the request - {err:?}"))?;
    if resp.status() != StatusCode::OK {
        return Err(format!("Unexpected status code: {}", resp.status()));
    }
    let models: ModelList = resp
        .into_body()
        .json()
        .await
        .map_err(|err| format!("{err:?}"))?;
    Ok(models
        .data
        .into_iter()
        .map(|model| llm::Model {
            id: model.id,
            apis: api.clone().map_or(model.obelisk_apis, |api| vec![api]),
        })
        .collect())
}

/// Anthropic's own API authenticates with x-api-key, gateways with the bearer token.
fn anthropic_headers() -> Vec<(&'static str, String)> {
    let mut headers = vec![("anthropic-version", "2023-06-01".to_string())];
    if let Ok(api_key) = env::var(ENV_LLM_API_KEY) {
        headers.push(("x-api-key", api_key));
    }
    headers
}

async fn post(
    path: &str,
    headers: &[(&str, String)],
    body: serde_json::Value,
) -> Result<String, String> {
    let mut builder = request_builder()
        .header("Content-Type", "application/json")
        .method(Method::POST)
        .uri(format!("{}{path}", base_url()?));
    for (name, value) in headers {
        builder = builder.header(*name, value);
    }
    let req = builder
        .body(
            Body::from_json(&body)
                .map_err(|err| format!("cannot serialize the request - {err:?}"))?,
        )
        .map_err(|err| format!("cannot create the request - {err:?}"))?;
    let resp = Client::new()
        .send(req)
        .await
        .map_err(|err| format!("cannot send the request - {err:?}"))?;
    let status = resp.status();
    let mut body = resp.into_body();
    let text = body
        .str_contents()
        .await
        .map_err(|err| format!("cannot read the response - {err:?}"))?
        .to_string();
    if status != StatusCode::OK {
        return Err(format!("Unexpected status code: {status}, body: {text}"));
    }
    Ok(text)
}

fn parse_json<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|err| format!("cannot parse the response - {err}"))
}

fn system_text(messages: &[Message]) -> String {
    messages
        .iter()
        .filter(|m| m.role == Role::System)
        .map(|m| m.content.as_str())
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn non_system(messages: &[Message]) -> Vec<&Message> {
    messages.iter().filter(|m| m.role != Role::System).collect()
}

fn joined_text<'a>(blocks: impl Iterator<Item = &'a ContentBlock>, kind: &str) -> Option<String> {
    let text: String = blocks
        .filter(|block| block.kind == kind)
        .map(|block| block.text.as_str())
        .collect();
    (!text.is_empty()).then_some(text)
}

async fn chat_completions(settings: &Settings, messages: &[Message]) -> Result<String, String> {
    let body = serde_json::json!({
        "model": settings.model,
        "messages": messages,
        "max_tokens": settings.max_tokens,
    });
    let response: ChatResponse = parse_json(&post("/chat/completions", &[], body).await?)?;
    response
        .choices
        .into_iter()
        .next()
        .map(|choice| choice.message.content)
        .ok_or_else(|| "No response from the LLM".to_string())
}

/// System messages become `instructions`; the call is stateless and streamed, as some gateways require.
async fn responses(settings: &Settings, messages: &[Message]) -> Result<String, String> {
    let mut body = serde_json::json!({
        "model": settings.model,
        "input": non_system(messages),
        "max_output_tokens": settings.max_tokens,
        "store": false,
        "stream": true,
    });
    let instructions = system_text(messages);
    if !instructions.is_empty() {
        body["instructions"] = instructions.into();
    }
    let text = post(
        "/responses",
        &[("Accept", "text/event-stream".to_string())],
        body,
    )
    .await?;
    let output = parse_responses_stream(&text)?;
    joined_text(
        output
            .iter()
            .filter(|item| item.kind == "message")
            .flat_map(|item| &item.content),
        "output_text",
    )
    .ok_or_else(|| "No output text in the LLM response".to_string())
}

/// Collects the finished output items; the terminal event's `output` is the fallback, as some
/// gateways leave it empty.
fn parse_responses_stream(text: &str) -> Result<Vec<OutputItem>, String> {
    let mut items = Vec::new();
    let mut terminal = None;
    let events = text
        .lines()
        .filter_map(|line| line.trim().strip_prefix("data:"))
        .filter_map(|payload| serde_json::from_str::<StreamEvent>(payload.trim()).ok());
    for event in events {
        match event.kind.as_str() {
            "response.output_item.done" => items.extend(event.item),
            "response.completed" | "response.incomplete" | "response.failed" => {
                terminal = Some(event.response.unwrap_or_default());
            }
            _ => {}
        }
    }
    match terminal {
        Some(response) if response.status == "failed" => Err(format!(
            "LLM response failed: {}",
            response.error.unwrap_or_default()
        )),
        Some(response) if items.is_empty() => Ok(response.output),
        None if items.is_empty() => Err(format!(
            "LLM stream had no response event: {}",
            text.chars().take(500).collect::<String>()
        )),
        _ => Ok(items),
    }
}

async fn anthropic_messages(settings: &Settings, messages: &[Message]) -> Result<String, String> {
    let mut body = serde_json::json!({
        "model": settings.model,
        "max_tokens": settings.max_tokens,
        "messages": non_system(messages),
    });
    let system = system_text(messages);
    if !system.is_empty() {
        body["system"] = system.into();
    }
    let text = post("/messages", &anthropic_headers(), body).await?;
    let response: AnthropicResponse = parse_json(&text)?;
    joined_text(response.content.iter(), "text")
        .ok_or_else(|| "No text content in the LLM response".to_string())
}

async fn respond(user_prompt: String, settings: String) -> Result<String, String> {
    let mut settings: Settings = serde_json::from_str(&settings)
        .map_err(|err| format!("`settings_json` must be parseable - {err}"))?;
    let mut messages = std::mem::take(&mut settings.messages);
    messages.push(Message {
        role: Role::User,
        content: user_prompt,
    });
    match settings.api {
        Api::OpenaiChat => chat_completions(&settings, &messages).await,
        Api::OpenaiResponses => responses(&settings, &messages).await,
        Api::AnthropicMessages => anthropic_messages(&settings, &messages).await,
    }
}

impl Guest for Component {
    fn respond(user_prompt: String, settings: String) -> Result<String, String> {
        block_on(respond(user_prompt, settings))
    }

    fn list_models() -> Result<Vec<llm::Model>, String> {
        block_on(list_models())
    }
}

#[cfg(test)]
mod tests {
    use crate::Component;
    use crate::generated::exports::stargazers::llm::llm::Guest;
    use crate::{Api, Message, Role, Settings};
    use crate::{ENV_LLM_API_KEY, ENV_LLM_BASE_URL};

    fn set_up() {
        let test_token = std::env::var(format!("TEST_{ENV_LLM_API_KEY}")).unwrap_or_else(|_| {
            panic!("TEST_{ENV_LLM_API_KEY} must be set as an environment variable")
        });
        unsafe { std::env::set_var(ENV_LLM_API_KEY, test_token) };
        if let Ok(base_url) = std::env::var(format!("TEST_{ENV_LLM_BASE_URL}")) {
            unsafe { std::env::set_var(ENV_LLM_BASE_URL, base_url) };
        }
    }

    #[test]
    #[ignore]
    fn request_should_succeed() {
        set_up();

        let user_prompt = std::env::var("TEST_OPENAI_USER_PROMPT")
            .unwrap_or_else(|_| "Tell me about Rust programming.".to_string());
        let model = std::env::var("TEST_LLM_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_string());
        for api in [
            Api::OpenaiChat,
            Api::OpenaiResponses,
            Api::AnthropicMessages,
        ] {
            let settings_json = serde_json::to_string(&Settings {
                messages: vec![Message {
                    role: Role::System,
                    content: "You are a helpful assistant".to_string(),
                }],
                model: model.clone(),
                api,
                max_tokens: 50,
            })
            .unwrap();
            let res = Component::respond(user_prompt.clone(), settings_json).unwrap();
            println!("{res}");
        }
    }

    #[test]
    #[ignore]
    fn list_models_should_succeed() {
        set_up();
        let models = Component::list_models().unwrap();
        assert!(!models.is_empty());
    }
}
