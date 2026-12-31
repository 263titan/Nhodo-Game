"use client";

import { OrbitControls } from "@react-three/drei";
import { Canvas } from "@react-three/fiber";
import { useMemo } from "react";
import type { GameState } from "@/game/engine";

function Pebble({
  x,
  z,
  color,
  active = true,
}: {
  x: number;
  z: number;
  color: string;
  active?: boolean;
}) {
  return (
    <mesh position={[x, 0.18, z]} castShadow receiveShadow>
      <dodecahedronGeometry args={[0.18, 0]} />
      <meshStandardMaterial
        color={active ? color : "#4a3d32"}
        roughness={0.85}
        metalness={0.05}
      />
    </mesh>
  );
}

function Striker({ phase }: { phase: GameState["snapshot"]["phase"] }) {
  const y = phase === "StrikerAirborne" || phase === "Sweeping" ? 1.2 : 0.22;
  const x = phase === "AwaitingToss" ? -2.2 : -0.2;
  return (
    <group position={[x, y, 1.8]}>
      <mesh castShadow>
        <sphereGeometry args={[0.24, 24, 24]} />
        <meshStandardMaterial
          color="#f0d6a8"
          roughness={0.35}
          metalness={0.15}
          emissive="#6a4a20"
          emissiveIntensity={0.15}
        />
      </mesh>
    </group>
  );
}

export function Arena({
  state,
  sweepEnabled,
  onSweep,
}: {
  state: GameState;
  sweepEnabled: boolean;
  onSweep: (id: number) => void;
}) {
  const playStones = state.stones.filter((stone) => stone.group === "PlayArea");
  const sweptStones = state.stones.filter((stone) => stone.group === "Swept");
  const bankedStones = state.stones.filter((stone) => stone.group === "Banked");

  const bankedLayout = useMemo(
    () =>
      bankedStones.map((stone, i) => ({
        ...stone,
        x: -3.8 + (i % 6) * 0.35,
        z: -2.8 + Math.floor(i / 6) * 0.35,
      })),
    [bankedStones],
  );

  return (
    <Canvas shadows camera={{ position: [0, 5.2, 5.2], fov: 45 }}>
      <color attach="background" args={["#87a6bf"]} />
      <fog attach="fog" args={["#87a6bf", 8, 18]} />
      <ambientLight intensity={0.7} />
      <directionalLight
        position={[4, 8, 3]}
        intensity={1.4}
        castShadow
        shadow-mapSize-width={1024}
        shadow-mapSize-height={1024}
      />
      <hemisphereLight args={["#dceeff", "#6a4e34", 0.35]} />

      <group position={[0, 0, 0]}>
        <mesh rotation={[-Math.PI / 2, 0, 0]} receiveShadow>
          <circleGeometry args={[4.2, 64]} />
          <meshStandardMaterial color="#8a653f" roughness={1} metalness={0} />
        </mesh>
        <mesh rotation={[-Math.PI / 2, 0, 0]} position={[0, 0.01, 0]}>
          <ringGeometry args={[3.8, 3.95, 64]} />
          <meshStandardMaterial color="#b88a58" roughness={1} />
        </mesh>
        <mesh rotation={[-Math.PI / 2, 0, 0]} position={[0, 0.01, 0]}>
          <circleGeometry args={[0.55, 48]} />
          <meshStandardMaterial color="#5b422b" roughness={1} />
        </mesh>
      </group>

      {playStones.map((stone) => (
        // biome-ignore lint/a11y/noStaticElementInteractions: R3F meshes use pointer events, not DOM semantics.
        <mesh
          key={stone.id}
          position={[stone.x, 0.18, stone.z]}
          castShadow
          receiveShadow
          onClick={(event) => {
            if (!sweepEnabled) return;
            event.stopPropagation();
            onSweep(stone.id);
          }}
          onPointerOver={() => {
            if (sweepEnabled) document.body.style.cursor = "pointer";
          }}
          onPointerOut={() => {
            document.body.style.cursor = "auto";
          }}
        >
          <dodecahedronGeometry args={[0.18, 0]} />
          <meshStandardMaterial
            color="#7a6a5a"
            roughness={0.85}
            metalness={0.05}
          />
        </mesh>
      ))}

      {sweptStones.map((stone, i) => (
        <Pebble
          key={stone.id}
          x={2.2 + (i % 4) * 0.35}
          z={1.2 + Math.floor(i / 4) * 0.35}
          color="#d89b4a"
        />
      ))}

      {bankedLayout.map((stone) => (
        <Pebble key={stone.id} x={stone.x} z={stone.z} color="#8fb06a" />
      ))}

      <Striker phase={state.snapshot.phase} />
      <OrbitControls
        enablePan={false}
        minDistance={5}
        maxDistance={10}
        maxPolarAngle={Math.PI / 2.2}
      />
    </Canvas>
  );
}
