# Nhodo Game

A modern digital interpretation of the traditional Southern African pebble game.

**Play it:** [263titan.github.io/Nhodo-Game](https://263titan.github.io/Nhodo-Game/) (GitHub Pages hosts the playable static web app; engineering docs live at [/docs/](https://263titan.github.io/Nhodo-Game/docs/)).

**Status:** playable web vertical slice backed by the Rust/WASM engine. The Rust core provides configurable rules profiles, repeated timed sweeps, player-owned sessions, pebble-group accounting, versioned replay verification, fixed-step 2D physics and turn validation. The Next.js/React client renders a React Three Fiber arena and drives the Rust engine through WebAssembly (with a TypeScript fallback when WASM is unavailable). An initial authenticated HTTP match host is implemented; it is currently single-process and in-memory. CI checks on main are green; production multiplayer hardening, richer input/audio and full physics-to-rules integration remain in progress.

## Engineering direction

- Rust is the renderer-independent authority for gameplay mathematics, simulation and rules.
- Fixed-step simulation, deterministic iteration and automated tests are foundational requirements.
- Regional and household rule variants must be explicit, configurable profiles—not assumptions hard-coded into the engine.
- TypeScript and HTML5 provide the client interface; Three.js / React Three Fiber provide 3D presentation.
- WebAssembly carries the authoritative Rust engine into the browser; the Rust match service is the initial authoritative multiplayer host and runs separately from static Pages hosting.
- Optimize from profiling, not guesswork.

## Workspace

```text
.
├── apps/web/                   # Next.js static-export playable client (R3F + WASM bridge)
├── crates/nhodo-core/          # Rust domain, simulation and wasm-bindgen API
├── services/nhodo-match-server/ # Authenticated HTTP match host
└── docs/                       # Architecture and protocol decisions
```

## Development

Install the current stable Rust toolchain (plus the `wasm32-unknown-unknown` target and `wasm-bindgen-cli`) and Node.js 24+, then run:

```bash
cargo test --workspace --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings

cd apps/web
npm ci
npm run typecheck
npm test
npm run build
npm run test:e2e
```

To build the WASM engine locally for the browser:

```bash
cargo build --release --target wasm32-unknown-unknown -p nhodo-core --locked
wasm-bindgen --target web --out-dir apps/web/public/wasm target/wasm32-unknown-unknown/release/nhodo_core.wasm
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
- Web checks run TypeScript validation, Vitest unit tests, Playwright end-to-end tests and a static export build.
- Security workflows run dependency advisory and license-policy checks, and CodeQL analysis.
- Dependabot tracks Cargo, npm and GitHub Actions updates weekly.
- GitHub Pages builds the Rust/WASM engine and deploys the exported playable app at the site root, with engineering documentation under `/docs/`.
- Version tags matching the crate version trigger native release packages, source archives, checksums and provenance attestations.

See [release process](docs/release-process.md) and [repository governance](docs/repository-governance.md).
