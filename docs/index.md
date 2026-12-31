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

The repository contains the initial Rust engine, a configurable turn/session model, action history and replay verification. The 3D client and network services remain future integration milestones.

## Explore

- [Architecture](architecture.md)
- [Rules profiles and gameplay state machine](rules-and-state-machine.md)
- [Release process](release-process.md)
- [Source repository](https://github.com/263titan/Nhodo-Game)
