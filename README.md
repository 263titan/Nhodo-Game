# Nhodo Game

A modern digital interpretation of the traditional Southern African pebble game.

**Status:** active engine development. The Rust core now includes configurable rules profiles, player-owned sessions, pebble-group accounting and deterministic action replay. Native and WebAssembly quality gates, security scans, documentation deployment and tagged release automation are configured; first green runs are still pending.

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
├── crates/nhodo-core/           # Rust domain and simulation core
├── services/nhodo-match-server/ # Authenticated HTTP match host
├── docs/                       # Architecture and protocol decisions
└── apps/                       # Future web and mobile clients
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
3. Expand the WebAssembly bridge and TypeScript client adapter.
4. Persist and harden the authoritative multiplayer service.
5. Build the 3D client, input handling, audio and haptics.

## Cultural note

Nhodo has regional and household variations. The game should represent these respectfully and avoid presenting one ruleset as universal.

## License

To be selected by the maintainers before public distribution.

## Automation

- Rust checks run on Linux, macOS and Windows, plus a WebAssembly compile target.
- Security workflows run dependency advisory and license-policy checks, and CodeQL analysis.
- Dependabot tracks Cargo and GitHub Actions updates weekly.
- GitHub Pages builds the engineering documentation from MkDocs.
- Version tags matching the crate version trigger native release packages, source archives, checksums and provenance attestations.

See [release process](docs/release-process.md) and [repository governance](docs/repository-governance.md).