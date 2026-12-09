# GitHub activity

`stargazers:github/account.account-info` fetches repositories and visible organization memberships
using the GitHub GraphQL API. Its signature is declared in [deployment.toml](../../../deployment.toml).

## Prerequisites
In the cloud the requests go through the GitHub integration, no token is needed.

Locally a [classic GitHub token](https://github.com/settings/tokens/) with `read:org` permission is required:
```sh
export GITHUB_TOKEN_STARGAZERS="..."
```

## Running the activity
```sh
# in repo root
just serve
```
In another terminal:
```sh
export OBELISK_API_TOKEN="..." # API startup token printed by `server run --dev`
obelisk execution submit --follow stargazers:github/account.account-info '["torvalds"]'
```
