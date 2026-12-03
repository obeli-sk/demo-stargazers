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
    workflow_obelisk_ext::workflow as imported_workflow_ext,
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

    fn backfill(repo: String) -> Result<(), String> {
        let page_size = 5;
        let mut cursor = None;
        while let Some(resp) =
            github::account::list_stargazers(&repo, page_size, cursor.as_deref())?
        {
            let got_whole_page = resp.logins.len() == usize::from(page_size);
            for login in resp.logins {
                // This is a direct function call, and will not be intercepted by Obelisk.
                Self::star_added(login, repo.clone())?;
                // To submit a child workflow instead, use:
                // stargazers::workflow::workflow::star_added(&login, &repo)?;
            }
            if !got_whole_page {
                break;
            }
            cursor = Some(resp.cursor);
        }
        Ok(())
    }

    fn backfill_parallel(repo: String) -> Result<(), String> {
        let page_size = 5;
        let mut cursor = None;
        while let Some(resp) =
            github::account::list_stargazers(&repo, page_size, cursor.as_deref())?
        // direct call to an activity
        {
            let mut join_set_batch = Vec::new();
            for login in &resp.logins {
                let join_set = workflow_support::join_set_create_named(login)
                    .expect("github login does not contain illegal characters");
                // `-submit`-ting child executions without `-await`-ing results
                imported_workflow_ext::star_added_parallel_submit(&join_set, login, &repo)
                    .map_err(|err| format!("{err:?}"))?;
                join_set_batch.push(join_set);
            }
            if resp.logins.len() < usize::from(page_size) {
                // last batch gets closed here.
                break;
            }
            cursor = Some(resp.cursor);
            // `join_set_batch` is automatically closed here, as it is removed from the scope.
            // Parent workflow will block until all child workflows finish.
        }
        Ok(())
    }
}

/// APIs `respond` speaks, in the vocabulary of the Obelisk LLM integration's `obelisk_apis`.
const APIS: [&str; 3] = ["openai_chat", "openai_responses", "anthropic_messages"];
const DEFAULT_API: &str = "openai_chat";

fn string_setting(
    settings: &serde_json::Map<String, serde_json::Value>,
    key: &str,
) -> Result<Option<String>, String> {
    match settings.get(key) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(value)) => Ok(Some(value.clone())),
        Some(other) => Err(format!(
            "LLM settings `{key}` must be a string, got {other}"
        )),
    }
}

/// Fills in `model` and `api` unless the settings name them. Without a model, the first one
/// advertising a supported API is used, else the first one offered by the LLM endpoint.
/// Without an API, the model's first advertised supported API is used, else chat completions.
fn with_model_and_api(settings_json: String) -> Result<String, String> {
    let mut settings: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&settings_json)
            .map_err(|err| format!("LLM settings must be a JSON object - {err}"))?;
    let model = string_setting(&settings, "model")?;
    let api = string_setting(&settings, "api")?;
    if let Some(api) = &api
        && !APIS.contains(&api.as_str())
    {
        return Err(format!(
            "LLM settings name an unsupported api '{api}', expected one of {}",
            APIS.join(", ")
        ));
    }
    if let (Some(model), Some(api)) = (&model, &api) {
        log::info(&format!(
            "Using model {model} over {api} from the LLM settings"
        ));
        return Ok(settings_json);
    }
    let models = llm::list_models()?;
    let supported = |candidate: &llm::Model| {
        candidate
            .apis
            .iter()
            .find(|api| APIS.contains(&api.as_str()))
            .cloned()
    };
    let (model, advertised) = if let Some(model) = model {
        log::info(&format!("Using model {model} from the LLM settings"));
        let advertised = models
            .iter()
            .find(|candidate| candidate.id == model)
            .and_then(supported);
        (model, advertised)
    } else {
        let compatible = models
            .iter()
            .find(|candidate| supported(candidate).is_some());
        let chosen = compatible
            .or(models.first())
            .ok_or("the LLM endpoint offers no models")?;
        log::info(&if compatible.is_some() {
            format!(
                "LLM settings name no model, using {}, the first one advertising a supported API",
                chosen.id
            )
        } else {
            format!(
                "LLM settings name no model and none advertises a supported API, using the first one, {}",
                chosen.id
            )
        });
        (chosen.id.clone(), supported(chosen))
    };
    let api = match (api, advertised) {
        (Some(api), _) => {
            log::info(&format!("Using {api} from the LLM settings"));
            api
        }
        (None, Some(api)) => {
            log::info(&format!(
                "Using {api}, the first supported API advertised for {model}"
            ));
            api
        }
        (None, None) => {
            log::info(&format!("Using the default {DEFAULT_API}"));
            DEFAULT_API.to_string()
        }
    };
    settings.insert("model".to_string(), model.into());
    settings.insert("api".to_string(), api.into());
    Ok(serde_json::Value::Object(settings).to_string())
}

fn err_to_string(err: AwaitNextExtensionError) -> String {
    format!("{err:?}")
}
