# Nhodo Engineering Architecture

## Boundary

The Rust crate owns gameplay-domain state, mathematical simulation and rule evaluation. Rendering and application code are adapters.

```text
Browser / Mobile Client (apps/web)
  Next.js static export + TypeScript input adapter
  Three.js / React Three Fiber renderer
                 | commands / snapshots / events
                 v
             nhodo-core (Rust)
       domain model | fixed-step simulation
       collision solver | turn state machine
       configurable rule profiles
                 |
        native tests / WebAssembly / server
```

## Simulation contract

- Ground-plane movement is 2D; striker height is a separate gameplay variable.
- Default simulation frequency is 120 Hz, independent of render frequency.
- Rendering interpolates snapshots rather than driving physics.
- Inputs are assigned to simulation ticks at the adapter boundary.
- Catch-up work is bounded after suspended tabs or long frames.
- Entity IDs and iteration order are stable.

## Planned turn flow

Ready → toss / airborne window → sweep-out → landing and catch validation → optional sweep-in → count and position evaluation → stage clear, foul or next turn.

Transitions and minimum-count rules belong to named rule profiles because Nhodo variants differ across communities and households.

## Physics maturity

The initial solver is a small, auditable foundation: 2D circle contacts, positional correction, normal impulses and exponential damping. It is not yet a production rigid-body engine. Future work includes continuous collision detection, boundary and pit geometry, mass, friction, calibrated restitution, collision events, replay tests and fuzz/property testing.

## WebAssembly ABI

Do not expose internal Rust structs as a permanent JavaScript ABI. Define a versioned interface with explicit commands, snapshots and event buffers. `crates/nhodo-core/src/wasm.rs` currently exposes a versioned JSON bridge (`WasmSession`) that owns both `GameSession` and `Simulation`: rules actions are validated first, and only accepted sweeps/ticks apply physics impulses and step the fixed-step solver. Begin with a compact typed-array snapshot; adopt shared memory only after profiling and a synchronization design.

## Multiplayer integrity

Clients submit player intents, not authoritative state mutations. The server validates intents against the same rules and simulation version. Record seeds, ruleset versions and input/tick history for replay and dispute investigation.

## Quality gates

Changes should pass formatting, linting and tests. Add benchmarks and cross-target deterministic replay checks before making performance claims.
