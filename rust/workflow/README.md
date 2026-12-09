# Stargazers workflow (Rust)

Rust implementation of the [Stargazers workflows](../../src/workflow/README.md).

## Running the workflow
Build the Rust components and run Obelisk with `rust/deployment.toml`, from the `rust` directory:
```sh
just serve
```
In another terminal:
```sh
export OBELISK_API_TOKEN="..." # API startup token printed by `server run --dev`
obelisk execution submit --follow stargazers:workflow/workflow.star-added-parallel '["tomasol","obeli-sk/obelisk"]'
```
