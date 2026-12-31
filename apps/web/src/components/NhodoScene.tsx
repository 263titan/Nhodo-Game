"use client";

import { useMemo, useRef } from "react";
import type { MutableRefObject } from "react";
import { Canvas, useFrame } from "@react-three/fiber";
import type { ThreeEvent } from "@react-three/fiber";
import { ContactShadows, RoundedBox } from "@react-three/drei";
import * as THREE from "three";
import type { RoundPhase, Vana } from "@/game/round-engine";
import { airtimeTicksFromDrag, amaiFlightDurationSeconds, sampleAmaiFlight } from "@/game/toss-physics";

type Props = {
  phase: RoundPhase;
  airtimeTicks: number;
  vana: Vana[];
  selectedBankIds: number[];
  onToss: (airtimeTicks: number) => void;
  onExtract: (id: number) => void;
  onSelectBank: (id: number) => void;
  tutorialMode?: boolean;
};

const stonePalette = ["#c5ad87", "#9d8b70", "#d0b38b", "#887a65", "#b69b76", "#a58b6a"];

function makeStoneGeometry(seed: number, detail = 1): THREE.IcosahedronGeometry {
  const geometry = new THREE.IcosahedronGeometry(1, detail);
  const vertices = geometry.attributes.position;
  for (let index = 0; index < vertices.count; index += 1) {
    const variation = 1
      + Math.sin((index + 1) * 12.9898 + seed * 7.13) * 0.075
      + Math.cos((index + 3) * 4.1414 + seed * 2.71) * 0.035;
    vertices.setXYZ(
      index,
      vertices.getX(index) * variation,
      vertices.getY(index) * variation,
      vertices.getZ(index) * variation,
    );
  }
  geometry.computeVertexNormals();
  return geometry;
}

function makePitFloorGeometry(): THREE.CircleGeometry {
  const geometry = new THREE.CircleGeometry(1.42, 72);
  const vertices = geometry.attributes.position;
  for (let index = 1; index < vertices.count; index += 1) {
    const angle = Math.atan2(vertices.getY(index), vertices.getX(index));
    const radius = 1 + Math.sin(angle * 3 + 0.7) * 0.025 + Math.cos(angle * 7 - 0.4) * 0.014;
    vertices.setXY(index, vertices.getX(index) * radius, vertices.getY(index) * radius);
  }
  geometry.computeVertexNormals();
  return geometry;
}

function makePitRimGeometry(): THREE.TorusGeometry {
  const geometry = new THREE.TorusGeometry(1.42, 0.14, 12, 72);
  const vertices = geometry.attributes.position;
  for (let index = 0; index < vertices.count; index += 1) {
    const angle = Math.atan2(vertices.getY(index), vertices.getX(index));
    const radius = 1 + Math.sin(angle * 3 + 0.7) * 0.035 + Math.cos(angle * 7 - 0.4) * 0.018;
    vertices.setXYZ(
      index,
      vertices.getX(index) * radius,
      vertices.getY(index) * radius,
      vertices.getZ(index) * radius,
    );
  }
  geometry.computeVertexNormals();
  return geometry;
}

function Pebble({ item, index, held, selected, interactive, onSelect, onHandMove }: {
  item: Vana; index: number; held: boolean; selected: boolean;
  interactive: boolean; onSelect: () => void; onHandMove: (event: ThreeEvent<PointerEvent>) => void;
}) {
  const mesh = useRef<THREE.Mesh>(null);
  const initialized = useRef(false);
  const previousHeld = useRef(held);
  const movementStart = useRef(0);
  const position = useMemo(() => {
    if (held) return new THREE.Vector3(((index % 5) - 2) * 0.24, 0.52 + Math.floor(index / 5) * 0.08, 1.05);
    const angle = index * 2.39996;
    const radius = 0.28 + (index % 4) * 0.19;
    return new THREE.Vector3(Math.cos(angle) * radius, 0.32 + (index % 3) * 0.025, Math.sin(angle) * radius);
  }, [held, index]);
  const rotation = useMemo(() => new THREE.Euler(0.2 + index * 0.11, index * 0.7, index * 0.31), [index]);
  const geometry = useMemo(() => makeStoneGeometry(item.id, 1), [item.id]);
  const scale = 0.78 + (index % 4) * 0.09;

  useFrame(({ clock }, delta) => {
    if (!mesh.current) return;
    if (previousHeld.current !== held) {
      previousHeld.current = held;
      movementStart.current = clock.elapsedTime;
    }
    if (!initialized.current) {
      mesh.current.position.copy(position);
      mesh.current.rotation.copy(rotation);
      initialized.current = true;
      return;
    }
    const distance = mesh.current.position.distanceTo(position);
    mesh.current.position.lerp(position, 1 - Math.exp(-delta * (held ? 12 : 8)));
    const travel = Math.min(1, (clock.elapsedTime - movementStart.current) / 0.42);
    const lift = movementStart.current > 0 ? Math.sin(travel * Math.PI) * (held ? 0.14 : 0.1) : 0;
    mesh.current.position.y = position.y + lift;
    mesh.current.rotation.x = THREE.MathUtils.damp(mesh.current.rotation.x, rotation.x, 9, delta);
    mesh.current.rotation.y = THREE.MathUtils.damp(mesh.current.rotation.y, rotation.y, 9, delta);
    mesh.current.rotation.z = THREE.MathUtils.damp(mesh.current.rotation.z, rotation.z + (distance > 0.025 ? 0.18 : 0), 8, delta);
    if (distance < 0.025) {
      mesh.current.position.y = position.y + Math.sin(clock.elapsedTime * 2.4 + item.id) * 0.0015;
    }
  });

  return (
    <>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: Three.js meshes are interactive game pieces. */}
      <mesh
        ref={mesh}
        scale={[scale * 0.31, scale * 0.22, scale * 0.27]}
        castShadow
        receiveShadow
        onPointerDown={(event) => {
          if (!interactive) return;
          event.stopPropagation();
          onSelect();
        }}
        onPointerMove={onHandMove}
        onClick={(event) => event.stopPropagation()}
      >
        <primitive object={geometry} attach="geometry" />
        <meshStandardMaterial color={stonePalette[item.id % stonePalette.length]} roughness={0.96} metalness={0} />
        {selected && (
          <mesh scale={1.18}>
            <icosahedronGeometry args={[1, 1]} />
            <meshBasicMaterial color="#e7bd7d" wireframe />
          </mesh>
        )}
      </mesh>
    </>
  );
}

function MovingHand({ target, phase, tutorialMode }: { target: MutableRefObject<THREE.Vector3>; phase: RoundPhase; tutorialMode: boolean }) {
  const hand = useRef<THREE.Group>(null);
  const previous = useRef(new THREE.Vector3(1.05, 0.55, 1.48));
  const demoTarget = useRef(new THREE.Vector3());
  useFrame(({ clock }, delta) => {
    if (!hand.current) return;
    const position = hand.current.position;
    const catchPhase = phase === "ExtractionCatch" || phase === "SweepCatch";
    const airbornePhase = phase === "ExtractionAirborne" || phase === "SweepAirborne";
    const sweepDirection = phase === "SweepAirborne" ? 1 : -1;
    demoTarget.current.set(
      catchPhase ? 0.86 : tutorialMode && airbornePhase ? sweepDirection * 0.7 + Math.sin(clock.elapsedTime * 1.7) * 0.85 : target.current.x,
      0.55,
      catchPhase ? 0.4 : tutorialMode && airbornePhase ? 0.45 + Math.cos(clock.elapsedTime * 1.7) * 0.65 : target.current.z,
    );
    const desired = tutorialMode || catchPhase ? demoTarget.current : target.current;
    const velocityX = desired.x - previous.current.x;
    const velocityZ = desired.z - previous.current.z;
    position.lerp(desired, 1 - Math.exp(-delta * 15));
    hand.current.rotation.z = THREE.MathUtils.clamp(-0.22 - velocityX * 0.16, -0.48, 0.12);
    hand.current.rotation.x = THREE.MathUtils.clamp(velocityZ * 0.12, -0.18, 0.18);
    previous.current.copy(desired);
  });
  return (
    <group ref={hand} position={[1.05, 0.55, 1.48]} rotation={[0, 0, -0.22]}>
      <mesh castShadow scale={[0.34, 0.12, 0.23]}>
        <capsuleGeometry args={[0.16, 0.38, 5, 10]} />
        <meshStandardMaterial color="#9b6549" roughness={0.78} />
      </mesh>
      {[-0.18, -0.06, 0.06, 0.18].map((x) => (
        <mesh key={x} position={[x, 0.025, -0.19]} rotation={[0.32, 0, x * 0.4]} castShadow>
          <capsuleGeometry args={[0.045, 0.2, 4, 8]} />
          <meshStandardMaterial color="#c18a68" roughness={0.76} />
        </mesh>
      ))}
    </group>
  );
}

function Amai({ airborne, airtimeTicks }: { airborne: boolean; airtimeTicks: number }) {
  const stone = useRef<THREE.Mesh>(null);
  const geometry = useMemo(() => makeStoneGeometry(97, 2), []);
  const flightStart = useRef<number | null>(null);
  useFrame(({ clock }) => {
    if (!stone.current) return;
    const now = clock.elapsedTime;
    if (!airborne) {
      flightStart.current = null;
      stone.current.position.set(0.86, 0.29, 0.4);
      stone.current.scale.set(1, 0.92, 1.05);
      return;
    }
    if (flightStart.current === null) flightStart.current = now;
    const elapsed = now - flightStart.current;
    const flight = sampleAmaiFlight(airtimeTicks, Math.min(elapsed, amaiFlightDurationSeconds(airtimeTicks)));
    stone.current.position.set(0.86 + flight.x, 0.29 + flight.y, 0.4);
    stone.current.rotation.set(
      now * (0.55 + flight.landingWeight * 0.3),
      now * (0.8 + flight.landingWeight * 0.45),
      now * (0.38 + flight.landingWeight * 0.2),
    );
    const squash = 1 - flight.landingWeight * 0.12;
    stone.current.scale.set(squash, 0.92 + flight.landingWeight * 0.08, squash);
  });
  return (
    <mesh ref={stone} position={[0.86, 0.29, 0.4]} scale={[1, 0.92, 1.05]} castShadow>
      <primitive object={geometry} attach="geometry" />
      <meshStandardMaterial color="#c49a61" roughness={0.94} metalness={0} />
    </mesh>
  );
}

function PlayingSurface({ phase, airtimeTicks, vana, selectedBankIds, onToss, onExtract, onSelectBank, tutorialMode = false }: Props) {
  const gestureStart = useRef<number | null>(null);
  const handTarget = useRef(new THREE.Vector3(1.05, 0.55, 1.48));
  const pitFloor = useMemo(() => makePitFloorGeometry(), []);
  const pitRim = useMemo(() => makePitRimGeometry(), []);
  const airborne = phase === "ExtractionAirborne" || phase === "SweepAirborne";
  const canExtract = phase === "ExtractionAirborne";
  const canBank = phase === "SweepAirborne";
  const held = vana.filter((item) => item.location === "Held");
  const tossPhase = phase === "AwaitingExtractionToss" || phase === "AwaitingSweepToss";
  const begin = (event: ThreeEvent<PointerEvent>) => {
    if (!tossPhase) return;
    event.stopPropagation();
    gestureStart.current = event.nativeEvent.clientY;
  };
  const moveHand = (event: ThreeEvent<PointerEvent>) => {
    handTarget.current.set(
      THREE.MathUtils.clamp(event.point.x, -2.05, 2.05),
      0.55,
      THREE.MathUtils.clamp(event.point.z, -1.65, 1.65),
    );
  };
  const release = (event: ThreeEvent<PointerEvent>) => {
    if (gestureStart.current === null || !tossPhase) return;
    event.stopPropagation();
    const distance = gestureStart.current - event.nativeEvent.clientY;
    gestureStart.current = null;
    onToss(airtimeTicksFromDrag(distance));
  };
  return (
    <>
      <color attach="background" args={["#211b14"]} />
      <fog attach="fog" args={["#211b14", 7, 13]} />
      <ambientLight intensity={1.25} />
      <directionalLight position={[-3, 6, 4]} intensity={3.1} castShadow shadow-mapSize={[1024, 1024]} />
      <pointLight position={[3, 2, -2]} intensity={1.4} color="#d8a66d" />
      <group position={[0, -0.38, 0]}>
        <RoundedBox args={[5.8, 0.42, 4.8]} radius={0.24} smoothness={5} receiveShadow castShadow>
          <meshStandardMaterial color="#6b4c32" roughness={0.98} />
        </RoundedBox>
        <mesh position={[0, 0.23, 0]} receiveShadow>
          <boxGeometry args={[5.56, 0.08, 4.56]} />
          <meshStandardMaterial color="#98734c" roughness={1} />
        </mesh>
        <mesh position={[0, 0.3, 0]} rotation={[-Math.PI / 2, 0, 0]} receiveShadow>
          <planeGeometry args={[5.5, 4.5]} />
          <meshStandardMaterial color="#806044" roughness={1} />
        </mesh>
        <mesh position={[-0.12, 0.22, -0.04]} rotation={[-Math.PI / 2, 0, 0]} receiveShadow>
          <primitive object={pitFloor} attach="geometry" />
          <meshStandardMaterial color="#35291f" roughness={1} />
        </mesh>
        <mesh position={[-0.12, 0.28, -0.04]} rotation={[-Math.PI / 2, 0, 0]} castShadow>
          <primitive object={pitRim} attach="geometry" />
          <meshStandardMaterial color="#b18b5f" roughness={0.9} />
        </mesh>
        <mesh position={[0, 0.43, 0]} rotation={[-Math.PI / 2, 0, 0]} onPointerDown={begin} onPointerMove={moveHand} onPointerUp={release}>
          <planeGeometry args={[5.45, 4.45]} />
          <meshBasicMaterial transparent opacity={0} />
        </mesh>
        {vana.filter((item) => item.location !== "Banked").map((item) => {
          const isHeld = item.location === "Held";
          const index = isHeld ? held.findIndex((stone) => stone.id === item.id) : item.id;
          return (
            <Pebble
              key={item.id}
              item={item}
              index={index}
              held={isHeld}
              selected={selectedBankIds.includes(item.id)}
              interactive={isHeld ? canBank : canExtract}
              onSelect={() =>
                isHeld ? onSelectBank(item.id) : onExtract(item.id)
              }
              onHandMove={moveHand}
            />
          );
        })}
        <Amai airborne={airborne} airtimeTicks={airtimeTicks} />
        <MovingHand target={handTarget} phase={phase} tutorialMode={tutorialMode} />
      </group>
      <ContactShadows position={[0, -0.16, 0]} opacity={0.42} scale={7} blur={2.5} far={3} />
    </>
  );
}

export function NhodoScene(props: Props) {
  return (
    <div className="nhodo-scene" data-testid="nhodo-scene" role="group" aria-label="Interactive three-dimensional Nhodo playing surface">
      <Canvas camera={{ position: [0, 5.2, 6.4], fov: 42 }} dpr={[1, 1.7]} shadows>
        <PlayingSurface {...props} />
      </Canvas>
      <div className="scene-hint" aria-hidden="true">
        {props.phase.startsWith("Awaiting") ? "PRESS & LIFT TO TOSS" : props.phase.endsWith("Airborne") ? "MOVE · SCOOP · CATCH" : "KEEP YOUR EYE ON AMAI"}
      </div>
    </div>
  );
}
