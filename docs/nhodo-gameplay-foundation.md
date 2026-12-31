# Nhodo gameplay foundation and experience direction

## Purpose

This document defines the first playable design baseline for the Nhodo digital game. The objective is to preserve the recognisable physical logic of the hand game rather than present a generic pebble-collection game.

This baseline follows the supplied description of a common scoop-out / sweep-in sequence. Nhodo, kudoda and diketo are related names and practices, but play can vary by community, household and region. This is a versioned design profile, not a claim that one rule sequence is universal. Cultural review and provenance are required before presenting it as an authoritative traditional ruleset.

## Physical vocabulary and playfield

- **Pit**: the central shallow depression or marked circle containing the small pebbles.
- **Vana / hodo**: the small playing pebbles.
- **Amai / mudodo**: the larger striker pebble tossed into the air and caught by the same hand.
- **Bank / score pile**: pebbles deliberately kept outside the pit after a successful sweep-in.

The standard visual setup for this digital profile is 12 small pebbles in the pit and one larger striker in the player's hand. The profile should support 10–20 small pebbles without changing the core interaction.

The playfield should communicate three distinct physical regions at a glance: the central pit, the temporary hand/work area for extracted pebbles, and the banked score area. Avoid scattering all stones uniformly around a generic arena.

## Core cycle

A complete banking cycle has two separate toss-and-catch actions. Both use the same hand.

### A. Scoop-out / extraction

1. The player starts with the small pebbles in the pit and the amai ready in hand.
2. The player tosses the amai.
3. While the amai is airborne, the player scoops a selected batch of vana out of the pit.
4. The player catches the amai with the same hand.
5. The extracted batch is held in a temporary state; none of those pebbles are banked yet.

The selected batch size can vary by play style and stage strategy. A profile may require the player to clear the pit in batches or permit scooping all remaining pebbles in one throw. The game must not silently equate extraction with scoring.

### B. Sweep-in / banking

1. The player tosses the amai again.
2. While it is airborne, the player pushes the extracted batch back into the pit.
3. The player deliberately leaves exactly the stage target number outside the pit. Those retained pebbles move to the bank.
4. The player catches the amai with the same hand.
5. The cycle succeeds only when the catch and the exact banking count are both valid.

All non-banked extracted pebbles return to the pit. The banked pebbles remain outside and count toward the player's score.

## Stage progression

The stage target is the number of pebbles deliberately retained outside the pit per successful sweep-in:

| Stage        | Required bank per successful sweep-in |
| ------------ | -------------------------------------: |
| 1            |                                      1 |
| 2            |                                      2 |
| 3            |                                      3 |
| Later stages | Continue the configured progression   |

A stage is cleared when no unbanked pebbles remain in the pit and no extracted batch remains unresolved. The next stage then begins with a fresh configured set of small pebbles. The game must not advance a stage merely because one toss-and-catch action succeeded.

The digital profile should begin with 10–12 small pebbles. Higher challenge profiles can use up to 20, shorter catch windows, more demanding targets or more precise input requirements. Difficulty should remain readable and fair.

## Foul conditions

The following are turn-ending fouls in this design baseline:

- The player fails to catch the amai.
- The player fails to extract the required batch before the catch.
- The player fails to return/bank the exact required count before the catch.
- The player moves or touches pebbles outside the intended selection.

On a foul, the active player's unbanked temporary batch returns to the pit, already banked pebbles remain banked, and the turn passes according to the selected profile. The interface should show the reason clearly and animate the physical consequence; it should not use unexplained generic error messages.

The exact consequences of a foul, turn rotation, and whether a miss costs a life or passes the turn must be configurable by rules profile.

## Input and timing model

- The amai toss is a deliberate action, not a static phase toggle.
- Toss strength can influence hang time, but the relationship must be learnable and bounded. A higher toss can provide more sorting time; a quick toss can reward confident execution without making the low toss strictly dominant.
- Extraction and return actions are distinct gesture windows.
- The same hand performs the scoop/sweep and catches the amai.
- Catch timing needs a clear visual and audio cue, with optional haptics on supported devices.
- The simulation clock is authoritative. UI animation must not decide whether a move is legal.
- Touch, mouse and keyboard are input adapters for the same underlying domain actions.

## Required domain model changes

The existing PlayArea / Swept / Banked ledger is insufficient to express the two-phase cycle clearly. The domain model should explicitly represent:

- pebbles in the pit;
- pebbles temporarily extracted and held for the current cycle;
- pebbles permanently banked, with player ownership;
- current cycle action: awaiting extraction toss, extraction airborne, extraction selection, extraction catch, awaiting sweep-in toss, sweep-in airborne, return/bank selection, sweep-in catch;
- current extracted batch and exact bank target;
- stage completion based on an empty pit and no unresolved batch;
- fouls with an explicit reason and configurable recovery policy.

The Rust engine is authoritative. The TypeScript implementation should either be a thin adapter/fallback with matching conformance tests or be removed from production gameplay. WASM and native Rust tests must verify the same fixtures.

## Player-facing visual direction

The main gameplay screen should be a focused playing surface, not a developer dashboard.

- Make the pit the visual centre and keep the small pebbles visibly inside it until extracted.
- Give the amai a distinct shape, size, material and flight arc.
- Show a hand that reaches into the pit, gathers a batch, and catches the amai. The player's hand is the centre of the interaction, not a decorative avatar.
- Place the temporary batch near the hand and the banked stones in a clearly separate score pile.
- Use warm, tactile materials: natural stone variation, packed earth, soft daylight and restrained local craft-inspired graphic detailing. Avoid generic fantasy motifs or tokenistic cultural decoration.
- The HUD should be quiet and contextual: stage, required bank count, remaining pit count, banked score and a clear phase cue.
- Show one clear next action at a time. Hide developer controls and engine diagnostics from the normal play mode.
- Design mobile portrait first, with responsive landscape/desktop support.
- Provide accessible alternatives for gestures and clear reduced-motion / sound controls.

## Screen flow

1. **Title / identity**: Nhodo title, concise explanation, Play and Learn controls.
2. **Mode and rules profile**: solo practice or local pass-and-play; clearly name the selected rules profile and its provenance.
3. **Tutorial**: demonstrate the amai toss, scoop-out, catch, second toss, sweep-in and catch.
4. **Gameplay**: pit-centred playfield with stage target and contextual gesture guidance.
5. **Result**: banked stones, completed stages, fouls and replay/continue options.

## Acceptance criteria for the next gameplay vertical slice

- A player must perform an extraction toss, extract a batch and catch the amai before banking can begin.
- A separate sweep-in toss must return non-banked extracted pebbles to the pit and leave exactly the stage target outside.
- The player cannot bank stones during extraction.
- The player cannot progress a stage while any unbanked pebbles remain in the pit or any extracted batch is unresolved.
- A foul cannot erase previously banked stones.
- Tests cover batch extraction, exact banking, missed catch in both phases, wrong retained count, extra-pebble interaction, pit-cleared progression, stage reset and profile variations.
- The normal player UI has no manual tick or debug engine controls.
- Touch interaction works without requiring orbiting a 3D camera; camera controls must not interfere with selecting pebbles.

## Open decisions for cultural validation

Before locking a public-facing rules profile, confirm with knowledgeable players:

1. Whether the common digital baseline should extract one pebble at a time, a chosen handful, or allow either.
2. Whether each successful sweep-in banks exactly the stage target from the extracted batch, and how the batch is chosen.
3. Whether a stage resets to a fresh set of pebbles after clearing the pit, or uses another local progression convention.
4. Whether a foul passes the turn, costs a life, resets a stage, or follows another local convention.
5. The preferred local terms and spelling for the intended launch community.

Until these questions are validated, keep the profile explicitly labelled as a playable interpretation based on the supplied description.
