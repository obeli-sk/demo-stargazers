use cynic::GraphQlResponse;
use generated::export;
use generated::exports::stargazers::github::account::Guest;
use generated::exports::stargazers::github::account::Stargazers;
use serde::Serialize;
use stargazers::{
    QueryStargazers, QueryStargazersVariables, Repository, StargazerConnection, StargazerEdge,
    UniformResourceLocatable,
};
use wstd::{
    http::{Body, Client, Method, Request, StatusCode},
    runtime::block_on,
};
mod stargazers;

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
    variables: serde_json::Value,
}

async fn send_query<T: Serialize, R: serde::de::DeserializeOwned>(query: T) -> Result<R, String> {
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

fn extract_stargazers(
    resp: GraphQlResponse<QueryStargazers>,
) -> Result<Option<Stargazers>, String> {
    match resp {
        GraphQlResponse {
            data:
                Some(QueryStargazers {
                    resource:
                        Some(UniformResourceLocatable::Repository(Repository {
                            stargazers:
                                StargazerConnection {
                                    nodes: Some(nodes),
                                    edges: Some(mut edges),
                                },
                            __typename: _,
                        })),
                }),
            errors: None,
        } => match edges.pop() {
            Some(Some(StargazerEdge { cursor })) => {
                let logins = nodes
                    .into_iter()
                    .filter_map(|user| user.map(|u| u.login))
                    .collect();
                Ok(Some(Stargazers { cursor, logins }))
            }
            _ => Ok(None),
        },
        other => Err(format!("Unexpected response - {other:?}")),
    }
}

impl Guest for Component {
    fn account_info(login: String) -> Result<String, String> {
        let query = GraphQLRequest {
            query: QUERY_ACCOUNT_INFO,
            variables: serde_json::to_value(&UserArguments { login })
                .expect("`UserArguments` must be serializable"),
        };
        let resp: GraphQlResponse<serde_json::Value> = block_on(send_query(query))?;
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

    fn list_stargazers(
        repo: String,
        page_size: u8,
        cursor: Option<String>,
    ) -> Result<Option<Stargazers>, String> {
        use cynic::QueryBuilder;
        let vars = QueryStargazersVariables {
            cursor,
            page: i32::from(page_size),
            repo: stargazers::Uri(repo),
        };
        let query = QueryStargazers::build(vars);
        let resp: GraphQlResponse<QueryStargazers> = block_on(send_query(query))?;
        extract_stargazers(resp)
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
    use crate::{
        ENV_GITHUB_API_BASE_URL, ENV_GITHUB_TOKEN, extract_stargazers, stargazers::QueryStargazers,
    };
    use cynic::GraphQlResponse;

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

    #[test]
    #[ignore]
    fn list_stargazers_request_should_succeed() {
        set_up();
        let repo =
            std::env::var("TEST_GITHUB_REPO").expect("`TEST_GITHUB_REPO` envvar must be set");
        let page_size = 5;
        let cursor = std::env::var("TEST_GITHUB_STARGAZERS_CURSOR").ok();
        let res = Component::list_stargazers(repo, page_size, cursor);
        let res = res.unwrap();
        println!("{res:?}");
    }

    #[test]
    fn extract_stargazers_should_return_last_cursor_and_logins() {
        let resp = serde_json::json!(
            {
              "data": {
                "resource": {
                  "__typename": "Repository",
                  "stargazers": {
                    "nodes": [
                      {
                        "login": "aa"
                      },
                      {
                        "login": "bb"
                      }
                    ],
                    "edges": [
                      {
                        "cursor": "cc"
                      },
                      {
                        "cursor": "dd"
                      }
                    ]
                  }
                }
              }
            }
        );
        let resp: GraphQlResponse<QueryStargazers> = serde_json::from_value(resp).unwrap();
        let resp = extract_stargazers(resp).unwrap();
        let resp = resp.unwrap();
        assert_eq!("dd", resp.cursor);
        assert_eq!(vec!["aa".to_string(), "bb".to_string()], resp.logins);
    }

    #[test]
    fn extract_empty_stargazers_should_return_none() {
        let resp = serde_json::json!(
            {
              "data": {
                "resource": {
                  "__typename": "Repository",
                  "stargazers": {
                    "nodes": [],
                    "edges": []
                  }
                }
              }
            }
        );
        let resp: GraphQlResponse<QueryStargazers> = serde_json::from_value(resp).unwrap();
        let resp = extract_stargazers(resp).unwrap();
        assert!(resp.is_none());
    }
}
