# Nhodo Game

**A dedicated digital Nhodo platform—not a generic pebble game with a cultural skin.**

We are building our own deterministic simulation technology, configurable cultural rules and a presentation experience worthy of the original game.

## Engineering principles

- Rust owns authoritative game rules, session state and simulation.
- Rules variations are named, versionable profiles, never assumptions hidden in code.
- Every accepted player action is recorded and can be replayed deterministically.
- Rendering, audio, input and networking are adapters around the domain engine.
- Releases are tested, checksummed and accompanied by build provenance.

## Project status

The Rust core now supports player-owned sessions, repeated timed sweep actions, pebble-group accounting, versioned JSON replays and a renderer-independent ground-plane simulation with adaptive collision microsteps, arena boundaries and an optional pit capture zone. An initial authenticated HTTP match host is available in the match-server service; it is currently single-process and in-memory, and is not production-ready.

## Playable client

The GitHub Pages site root now hosts the playable Next.js/React Three Fiber client backed by the Rust engine through WebAssembly. These engineering documents are published under `/docs/` on the same site. The authoritative Tokio/Axum match service runs as a separate service and is not hosted on static Pages.

## Explore

- [Play Nhodo](https://263titan.github.io/Nhodo-Game/)
- [Architecture](architecture.md)
- [Nhodo gameplay foundation and experience direction](nhodo-gameplay-foundation.md)
- [Rules profiles and current state machine](rules-and-state-machine.md)
- [Replay and multiplayer protocol](replay-and-multiplayer-protocol.md)
- [Match server](match-server.md)
- [Persistent multiplayer storage](persistent-multiplayer.md)
- [Release process](release-process.md)
- [Source repository](https://github.com/263titan/Nhodo-Game)
