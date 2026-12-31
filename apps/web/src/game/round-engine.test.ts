import { describe, expect, it } from "vitest";
import { applyRoundAction, createRound, type RoundState } from "./round-engine";

function advanceToCatch(state: RoundState): RoundState {
  let next = state;
  while (next.ticksUntilCatch > 0) {
    next = applyRoundAction(next, "AdvanceAirborneTick");
  }
  return next;
}

function extraction(state: RoundState, ids: number[]): RoundState {
  let next = applyRoundAction(state, { TossAmai: { airtime_ticks: 2 } });
  next = applyRoundAction(next, { Extract: { vana_ids: ids } });
  next = advanceToCatch(next);
  return applyRoundAction(next, { CatchAmai: { caught: true } });
}

function sweep(state: RoundState, ids: number[]): RoundState {
  let next = applyRoundAction(state, { TossAmai: { airtime_ticks: 2 } });
  next = applyRoundAction(next, { ReturnAndBank: { banked_ids: ids } });
  next = advanceToCatch(next);
  return applyRoundAction(next, { CatchAmai: { caught: true } });
}

describe("Nhodo scoop-out and sweep-in loop", () => {
  it("keeps extracted vana temporary until a separate sweep-in catch", () => {
    let state = extraction(createRound(), [0, 1, 2]);
    expect(state.phase).toBe("AwaitingSweepToss");
    expect(state.pitCount).toBe(9);
    expect(state.heldCount).toBe(3);
    expect(state.bankedCount).toBe(0);
    state = sweep(state, [0]);
    expect(state.pitCount).toBe(11);
    expect(state.heldCount).toBe(0);
    expect(state.bankedCount).toBe(1);
  });

  it("fouls an incorrect bank count and returns temporary vana", () => {
    let state = extraction(createRound(), [0, 1, 2]);
    state = applyRoundAction(state, { TossAmai: { airtime_ticks: 1 } });
    state = applyRoundAction(state, { ReturnAndBank: { banked_ids: [0, 1] } });
    state = advanceToCatch(state);
    state = applyRoundAction(state, { CatchAmai: { caught: true } });
    expect(state.lastFoul).toBe("WrongBankCount");
    expect(state.pitCount).toBe(12);
    expect(state.heldCount).toBe(0);
    expect(state.bankedCount).toBe(0);
  });

  it("preserves previously banked stones after a missed amai", () => {
    let state = extraction(createRound(), [0, 1, 2]);
    state = sweep(state, [0]);
    state = extraction(state, [3, 4]);
    state = applyRoundAction(state, { TossAmai: { airtime_ticks: 1 } });
    state = applyRoundAction(state, { ReturnAndBank: { banked_ids: [3] } });
    state = advanceToCatch(state);
    state = applyRoundAction(state, { CatchAmai: { caught: false } });
    expect(state.bankedCount).toBe(1);
    expect(state.pitCount).toBe(11);
    expect(state.heldCount).toBe(0);
  });

  it("advances only after the pit is cleared and keeps the bank across stages", () => {
    let state = createRound(10, 2);
    for (let stage = 1; stage <= 2; stage += 1) {
      while (state.stage === stage && state.phase !== "SessionComplete") {
        const ids = state.vana.filter((item) => item.location === "Pit").map((item) => item.id);
        state = extraction(state, ids);
        const bankIds = state.vana
          .filter((item) => item.location === "Held")
          .slice(0, state.bankTarget)
          .map((item) => item.id);
        state = sweep(state, bankIds);
      }
    }
    expect(state.phase).toBe("SessionComplete");
    expect(state.completedStages).toBe(2);
    expect(state.bankedCount).toBe(20);
    expect(state.vana.filter((item) => item.location === "Banked")).toHaveLength(20);
  });
});
