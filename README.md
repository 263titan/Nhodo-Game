# Nhodo Game

A modern digital interpretation of the traditional Southern African pebble game.

**Status:** foundational engine scaffold; active development.

## Engineering direction

- Rust is the renderer-independent authority for gameplay mathematics, simulation and rules.
- Fixed-step simulation, deterministic iteration and automated tests are foundational requirements.
- Regional and household rule variants must be explicit, configurable profiles—not assumptions hard-coded into the engine.
- TypeScript and HTML5 provide the client interface; Three.js / React Three Fiber provide 3D presentation.
- Next.js and Node.js services are optional application infrastructure for accounts, matchmaking and leaderboards.
- Optimize from profiling, not guesswork.

## Workspace

```text
.
├── crates/nhodo-core/   # Rust domain and simulation core
├── docs/                # Architecture decisions
└── apps/                # Future web and mobile clients
```

## Development

Install the current stable Rust toolchain, then run:

```bash
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

## Roadmap

1. Core mathematics and simulation tests.
2. Complete turn state machine and configurable rule profiles.
3. Versioned WebAssembly interface and TypeScript adapter.
4. 3D client, input handling, audio and haptics.
5. Accounts, leaderboards and authoritative multiplayer validation.

## Cultural note

Nhodo has regional and household variations. The game should represent these respectfully and avoid presenting one ruleset as universal.

## License

To be selected by the maintainers before public distribution.
