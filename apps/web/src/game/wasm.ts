export interface PhysicsStone {
  id: number;
  x: number;
  z: number;
  active: boolean;
}

export type WasmNhodoRoundHandle = {
  snapshot_json(): string;
  vana_json(): string;
  apply_action_json(actionJson: string): string;
  history_len(): number;
};

export type WasmSessionHandle = {
  snapshot_json(): string;
  players_json(): string;
  pebbles_json(): string;
  rules_json(): string;
  physics_stones_json(): string;
  step_physics_json(seconds: number): string;
  apply_action_json(actionJson: string): string;
  summary_json(): string;
  history_len(): number;
};

type WasmModule = {
  default: (input?: unknown) => Promise<unknown>;
  WasmSession: new (configJson: string) => WasmSessionHandle;
  WasmNhodoRound: new (configJson: string) => WasmNhodoRoundHandle;
  nhodo_abi_version(): number;
  nhodo_replay_format_version(): number;
};

let modPromise: Promise<WasmModule | null> | null = null;

export async function loadNhodoWasm(): Promise<WasmModule | null> {
  if (modPromise) return modPromise;
  modPromise = (async () => {
    const paths = ["/Nhodo-Game/wasm/nhodo_core.js", "/wasm/nhodo_core.js"];
    for (const path of paths) {
      try {
        const mod = (await import(
          /* webpackIgnore: true */ path
        )) as WasmModule;
        await mod.default();
        return mod;
      } catch {
        // Try the next deployment path.
      }
    }
    return null;
  })();
  return modPromise;
}
