use crate::generated::exports::stargazers::workflow::workflow::Guest;
use generated::export;
use generated::obelisk::{
    log::log, types::execution::AwaitNextExtensionError, workflow::workflow_support,
};
use generated::stargazers::{
    db,
    db_obelisk_ext::llm::{get_settings_json_await_next, get_settings_json_submit},
    github,
    github_obelisk_ext::account::{account_info_await_next, account_info_submit},
    llm::llm,
};

mod generated {
    #![allow(clippy::empty_line_after_outer_attr)]
    include!(concat!(env!("OUT_DIR"), "/any.rs"));
}

struct Component;
export!(Component with_types_in generated);

impl Guest for Component {
    fn star_added(login: String, repo: String) -> Result<(), String> {
        // 1. Persist the user giving a star to the project.
        let description = db::user::add_star_get_description(&login, &repo)?;
        if description.is_none() {
            // 2. Fetch the account info from GitHub.
            let info = github::account::account_info(&login)?;
            // 3. Fetch the prompt from the database.
            let settings_json = with_model_and_api(db::llm::get_settings_json()?)?;
            // 4. Generate the user's description.
            let description = llm::respond(&info, &settings_json)?;
            // 5. Persist the generated description.
            db::user::update_user_description(&login, &description)?;
        }
        Ok(())
    }

    fn star_added_parallel(login: String, repo: String) -> Result<(), String> {
        // Persist the user giving a star to the project.
        let description = db::user::add_star_get_description(&login, &repo)?;
        if description.is_none() {
            // Create two join sets for the two child executions.
            let join_set_info = workflow_support::join_set_create_named(&format!("info_{login}"))
                .expect("github login does not contain illegal characters");
            let join_set_settings =
                workflow_support::join_set_create_named(&format!("settings_{login}"))
                    .expect("github login does not contain illegal characters");
            // Submit the two child executions asynchronously.
            account_info_submit(&join_set_info, &login).map_err(|err| format!("{err:?}"))?;
            get_settings_json_submit(&join_set_settings).map_err(|err| format!("{err:?}"))?;
            // Await the results.
            let info = account_info_await_next(&join_set_info).map_err(err_to_string)??;
            let settings_json = with_model_and_api(
                get_settings_json_await_next(&join_set_settings).map_err(err_to_string)??,
            )?;
            // Generate the user's description.
            let description = llm::respond(&info, &settings_json)?;
            // Persist the generated description.
            db::user::update_user_description(&login, &description)?;
        }
        Ok(())
    }

    fn star_removed(login: String, repo: String) -> Result<(), String> {
        db::user::remove_star(&login, &repo)
    }
}

/// APIs `respond` speaks, in the vocabulary of the Obelisk LLM integration's `obelisk_apis`.
const APIS: [&str; 3] = ["openai_chat", "openai_responses", "anthropic_messages"];
const DEFAULT_API: &str = "openai_chat";

/// Sets `model` to the first one offered by the LLM endpoint and `api` to its first supported API,
/// else chat completions.
fn with_model_and_api(settings_json: String) -> Result<String, String> {
    let mut settings: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&settings_json)
            .map_err(|err| format!("LLM settings must be a JSON object - {err}"))?;
    let model = llm::list_models()?
        .into_iter()
        .next()
        .ok_or("the LLM endpoint offers no models")?;
    let advertised = model
        .apis
        .into_iter()
        .find(|api| APIS.contains(&api.as_str()));
    let (api, suffix) = match advertised {
        Some(api) => (api, ""),
        None => (DEFAULT_API.to_string(), " by default"),
    };
    log::info(&format!(
        "Using {}, the first model offered by the LLM endpoint, over {api}{suffix}",
        model.id
    ));
    settings.insert("model".to_string(), model.id.into());
    settings.insert("api".to_string(), api.into());
    Ok(serde_json::Value::Object(settings).to_string())
}

fn err_to_string(err: AwaitNextExtensionError) -> String {
    format!("{err:?}")
}
