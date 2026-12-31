# Nhodo Match Server

A minimal authenticated HTTP host around the authoritative Rust game engine.

## Endpoints

- `GET /healthz` — liveness.
- `POST /matches` — create a match (admin bearer token).
- `POST /matches/{match_id}/actions` — submit a sequenced command (player bearer token).
- `GET /matches/{match_id}/replay` — export a versioned replay (match member bearer token).

The service derives the actor identity from the bearer token configuration and passes that authenticated identity separately to `MatchAuthority`. It does not trust the command's embedded actor field. Sequence and stage checks, player turn ownership, rules validation and pebble accounting remain in the Rust engine.

## Run locally

Install the current stable Rust toolchain, then:

```sh
export NHODO_ADMIN_TOKEN="$(openssl rand -hex 32)"
export NHODO_PLAYER_TOKENS="7=$(openssl rand -hex 32),9=$(openssl rand -hex 32)"
export NHODO_BIND="127.0.0.1:8080"
cargo run -p nhodo-match-server
```

Create a match with an admin-authenticated JSON request containing `match_id`, a complete `rules` profile and the `players` array. Submit actions with the matching player's bearer token. The action JSON uses the `GameAction` serde representation from the engine. The action actor must match the player identity resolved from the token.

## Automated verification

Run the server's HTTP integration suite with:

```sh
cargo test -p nhodo-match-server
```

The suite exercises public health access, admin-only match creation, duplicate match rejection, bearer-token player identity binding (including actor-spoof rejection), and replay access control for match members versus outsiders. These tests run as part of the workspace Rust quality workflow.

## PostgreSQL migration foundation

A first durable-storage schema is provided at `migrations/0001_persistent_matches.sql`. It defines match metadata and checkpoints, participant membership, and an ordered append-only action ledger. The schema is documented in [Persistent multiplayer storage](../../docs/persistent-multiplayer.md). The current server has **not** yet been switched to this schema; it remains in-memory until a transactional PostgreSQL repository and recovery tests are implemented.

## Current operational boundary

This is an initial single-process service, not a production multiplayer deployment. Match state is held in memory and is lost on restart. Authentication tokens are configured as environment variables and are not a substitute for a proper identity provider. Before public deployment, add TLS termination, managed identity, token rotation, persistent transactional match storage, reconnect/resume, rate limiting, abuse monitoring, structured logs, health/readiness separation, backups and horizontal coordination. Do not expose this service directly to the public internet in its current form.
