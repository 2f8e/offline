# Offline

Sync and AI access for tools that work without a server, starting with [Planfile](https://github.com/2f8e/planfile).

Being built. One Docker app, written with Laravel for Rust: it syncs encrypted workspaces between devices, and has an MCP server for AI assistants, for the workspaces a person connects. `SPEC.md` says what it will be and in which order.

## Running it

You need Docker. So far the server only starts and says that it is up: accounts, sync and AI access are still being built.

1. Copy `compose.yaml` and `.env.example` into a folder (or a stack in Dockge) and rename the second to `.env`.
2. Set `APP_URL`, and `APP_KEY` to what `docker compose run --rm offline key` prints.
3. `docker compose up -d`, and point your reverse proxy at port 8080.

**All data is in the volume `data`. Deleting the stack together with its volumes deletes it.**

## Checks

```
cd server && cargo test                    # the server
node --test tests/client/*.test.mjs        # encryption, in Node
node tests/engine/expected.mjs             # what Planfile's code gives in Node
node tests/client/browsers.mjs             # encryption, in browsers; needs playwright-core
tests/container.sh                         # the image and the compose file
```

MIT, see `LICENSE`.
