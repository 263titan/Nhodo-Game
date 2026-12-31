import { describe, expect, it } from "vitest";
import { airtimeTicksFromDrag, sampleAmaiTrajectory } from "./toss-physics";

describe("deterministic amai toss profile", () => {
  it("maps a stronger upward pull to a longer catch window", () => {
    expect(airtimeTicksFromDrag(0)).toBe(3);
    expect(airtimeTicksFromDrag(80)).toBe(7);
    expect(airtimeTicksFromDrag(500)).toBe(12);
  });
  it("clamps invalid input and produces a repeatable arc", () => {
    expect(airtimeTicksFromDrag(Number.NaN)).toBe(3);
    expect(sampleAmaiTrajectory(8)).toEqual(sampleAmaiTrajectory(8));
    expect(sampleAmaiTrajectory(8)).toHaveLength(17);
    expect(sampleAmaiTrajectory(8)[8].y).toBeGreaterThan(0);
  });
});
