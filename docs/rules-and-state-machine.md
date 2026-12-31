# Nhodo rules and turn lifecycle

## Design boundary

The rules profile is the explicit, versionable description of a way to play. It is not a claim that one ruleset is universal. Regional and household variations should be captured as separately named profiles, reviewed with knowledgeable cultural contributors, and accompanied by provenance and attribution before publication.

The Rust domain layer owns:

- legal phase transitions;
- the turn ledger (stones remaining and stones swept);
- rule-profile validation and adjudication;
- outcome and domain-event production.

The renderer owns animation and presentation. Input adapters translate touch, pointer, controller or network input into domain actions. Neither is permitted to silently change the rules.

## Current turn lifecycle

```text
AwaitingToss
    | TossStriker(airtime_ticks > 0)
    v
StrikerAirborne
    | BeginSweep
    v
Sweeping
    | Sweep(stones)
    v
CatchWindow
    | CatchStriker(caught, remaining_stones)
    v
Resolved (foul) OR AwaitingToss (success; next stage)
```

The airborne clock can also open the catch window when its tick count reaches zero. A sweep is bounded by the authoritative remaining-stone ledger. The catch action's observed remaining count is checked against that ledger before adjudication.

A foul leaves the session in `Resolved`; the host must explicitly call `reset_fouled_turn` to begin another attempt. This keeps recovery and presentation policy outside the adjudicator.

## Rules profile

A profile currently declares:

- stable `id`, display name and description;
- starting stone count;
- minimum sweep count;
- stage-specific sweep targets (the last configured target repeats);
- remaining-stone policy: exact, at-least, or unrestricted;
- whether catching the striker is mandatory.

Validation rejects empty identity fields, zero starting stones, missing/invalid stage targets and a minimum sweep larger than the starting set.

The development example is deliberately labelled as an example, not as an authoritative cultural ruleset. Before adding production profiles, record the community/region, source contributor, review date, local terminology, and any known variations. Do not flatten disagreements into a single "official" rule.

## Domain events

The state machine emits small typed events such as `StrikerTossed`, `SweepRecorded`, `CatchWindowOpened`, `TurnSucceeded`, `FoulCommitted` and `StageAdvanced`. Audio, haptics, UI and analytics can subscribe without coupling those systems to the rules engine.

## Current limitations / next engineering steps

This is the first executable domain slice, not the final full game specification. Before production:

1. Confirm the canonical turn sequence and foul semantics with cultural reviewers and representative players.
2. Decide whether stones are removed, moved into a scored group, or otherwise tracked by each profile; extend the ledger to model those distinctions.
3. Add explicit stage completion, session completion, player/turn ownership and multi-player rules.
4. Add profile schema versioning, provenance metadata and serialization compatibility.
5. Add property-based transition tests, replay fixtures and deterministic multiplayer command validation.
6. Connect striker trajectory timing to the simulation clock through a narrow adapter; keep the state machine authoritative.
