use generated::export;
use generated::exports::stargazers::github::account::Guest;
use wstd::{
    http::{Body, Client, Method, Request, StatusCode},
    runtime::block_on,
};

const ENV_GITHUB_TOKEN: &str = "GITHUB_TOKEN_STARGAZERS";
const ENV_GITHUB_API_BASE_URL: &str = "GITHUB_API_BASE_URL";

mod generated {
    #![allow(clippy::empty_line_after_outer_attr)]
    include!(concat!(env!("OUT_DIR"), "/any.rs"));
}

struct Component;
export!(Component with_types_in generated);

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct GraphQLRequest {
    query: &'static str,
    variables: UserArguments,
}

#[derive(serde::Deserialize)]
struct GraphQLResponse {
    data: Option<serde_json::Value>,
    errors: Option<serde_json::Value>,
}

async fn send_query(query: GraphQLRequest) -> Result<GraphQLResponse, String> {
    let github_api_base_url = std::env::var(ENV_GITHUB_API_BASE_URL)
        .unwrap_or_else(|_| "https://api.github.com".to_string());
    let mut req = Request::builder()
        .header("Content-Type", "application/json")
        .header("User-Agent", "test");
    // In the cloud the GitHub integration proxy authenticates requests itself.
    if let Ok(github_token) = std::env::var(ENV_GITHUB_TOKEN) {
        req = req.header("Authorization", &format!("Bearer {github_token}"));
    }
    let req = req
        .method(Method::POST)
        .uri(format!("{github_api_base_url}/graphql"))
        .body(
            Body::from_json(&query)
                .map_err(|err| format!("cannot serialize the request - {err:?}"))?,
        )
        .map_err(|err| format!("cannot create the request - {err:?}"))?;
    let mut resp = Client::new()
        .send(req)
        .await
        .map_err(|err| format!("cannot send the request - {err:?}"))?;

    if resp.status() != StatusCode::OK {
        return Err(format!("Unexpected status code: {}", resp.status()));
    }
    resp.body_mut()
        .json()
        .await
        .map_err(|err| format!("deserialization error - {err:?}"))
}

impl Guest for Component {
    fn account_info(login: String) -> Result<String, String> {
        let query = GraphQLRequest {
            query: QUERY_ACCOUNT_INFO,
            variables: UserArguments { login },
        };
        let resp = block_on(send_query(query))?;
        if let Some(mut data) = resp.data {
            // backcompat: 0.1.0 account-info returns counts under stargazers.totalCount.
            if let Some(nodes) = data
                .pointer_mut("/user/topRepositories/nodes")
                .and_then(serde_json::Value::as_array_mut)
            {
                for repo in nodes
                    .iter_mut()
                    .filter_map(serde_json::Value::as_object_mut)
                {
                    if let Some(count) = repo.remove("stargazerCount") {
                        repo.insert(
                            "stargazers".into(),
                            serde_json::json!({ "totalCount": count }),
                        );
                    }
                }
            }
            Ok(data.to_string())
        } else {
            Err(format!("data part is missing, errors: {:?}", resp.errors))
        }
    }
}

const QUERY_ACCOUNT_INFO: &str = r#"
query UserInfoQuery($login: String!) {
  user(login: $login) {
    login

    ... on User {
        organizations(orderBy: {direction: DESC, field: CREATED_AT}, last: 10) {
          nodes {
            name
          }
        }
        topRepositories(orderBy: {direction: DESC, field: STARGAZERS}, first: 10) {
          nodes {
            owner {
              login
            }
            name
            homepageUrl
            isFork
            description
            languages(orderBy: {direction: DESC, field: SIZE}, first: 3) {
              nodes {
                name
              }
            }
            stargazerCount
          }
        }
      }
  }
}
"#;

#[derive(serde::Serialize, Debug)]
pub struct UserArguments {
    pub login: String,
}

#[cfg(test)]
mod tests {
    use crate::Component;
    use crate::generated::exports::stargazers::github::account::Guest;
    use crate::{ENV_GITHUB_API_BASE_URL, ENV_GITHUB_TOKEN};

    fn set_up() {
        let test_token = std::env::var(format!("TEST_{ENV_GITHUB_TOKEN}")).unwrap_or_else(|_| {
            panic!("TEST_{ENV_GITHUB_TOKEN} must be set as an environment variable")
        });
        unsafe { std::env::set_var(ENV_GITHUB_TOKEN, test_token) };
        if let Ok(base_url) = std::env::var(format!("TEST_{ENV_GITHUB_API_BASE_URL}")) {
            unsafe { std::env::set_var(ENV_GITHUB_API_BASE_URL, base_url) };
        }
    }

    #[test]
    #[ignore]
    fn account_info_request_should_succeed() {
        set_up();
        let username =
            std::env::var("TEST_GITHUB_LOGIN").expect("`TEST_GITHUB_LOGIN` envvar must be set");
        let response = Component::account_info(username.clone()).unwrap();
        let data: serde_json::Value = serde_json::from_str(&response).unwrap();
        assert_eq!(data["user"]["login"], username);
        let nodes = data["user"]["topRepositories"]["nodes"].as_array().unwrap();
        for repository in nodes.iter().filter(|node| !node.is_null()) {
            assert!(repository["stargazers"]["totalCount"].is_u64());
            assert!(repository.get("stargazerCount").is_none());
        }
    }
}
