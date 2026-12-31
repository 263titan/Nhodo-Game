# Contributing

## Engineering rules

- Rust owns authoritative game rules, turn state and simulation.
- UI, rendering, networking and audio are adapters; they must not make authoritative gameplay decisions.
- Add deterministic tests for every state transition and rule change.
- Represent cultural variants as named, documented profiles. Do not describe a development fixture as the universal Nhodo ruleset.
- Keep action histories replayable and validate all externally supplied commands.

## Local checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo doc --workspace --no-deps
cargo audit
cargo deny check
```

## Changes

Use focused commits and explain gameplay implications, compatibility impact and tests. Changes to cultural rules should document their source and review status.
