export const MIN_AIRTIME_TICKS = 3;
export const MAX_AIRTIME_TICKS = 12;

/** Maps a vertical one-finger pull to a stable, replayable amai hang-time. */
export function airtimeTicksFromDrag(distancePx: number): number {
  if (!Number.isFinite(distancePx)) return MIN_AIRTIME_TICKS;
  const lift = Math.max(0, Math.min(180, distancePx));
  return Math.max(MIN_AIRTIME_TICKS, Math.min(MAX_AIRTIME_TICKS, Math.round(MIN_AIRTIME_TICKS + lift / 20)));
}

/** Deterministic ballistic preview in normalized board units. */
export function sampleAmaiTrajectory(airtimeTicks: number, samples = 17): Array<{ x: number; y: number; t: number }> {
  const ticks = Math.max(MIN_AIRTIME_TICKS, Math.min(MAX_AIRTIME_TICKS, Math.round(airtimeTicks)));
  const count = Math.max(2, Math.floor(samples));
  return Array.from({ length: count }, (_, index) => {
    const t = index / (count - 1);
    return { t, x: 0.18 * Math.sin(Math.PI * t), y: 4 * (t * (1 - t)) * (ticks / MAX_AIRTIME_TICKS) };
  });
}
