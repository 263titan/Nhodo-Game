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
};

const stonePalette = ["#c5ad87", "#9d8b70", "#d0b38b", "#887a65", "#b69b76", "#a58b6a"];

function Pebble({ item, index, held, selected, interactive, onSelect, onHandMove }: {
  item: Vana; index: number; held: boolean; selected: boolean;
  interactive: boolean; onSelect: () => void; onHandMove: (event: ThreeEvent<PointerEvent>) => void;
}) {
  const position = useMemo<[number, number, number]>(() => {
    if (held) return [((index % 5) - 2) * 0.24, 0.52 + Math.floor(index / 5) * 0.08, 1.05];
    const angle = index * 2.39996;
    const radius = 0.28 + (index % 4) * 0.19;
    return [Math.cos(angle) * radius, 0.48 + (index % 3) * 0.035, Math.sin(angle) * radius];
  }, [held, index]);
  const scale = 0.78 + (index % 4) * 0.09;
  return (
    <mesh
      position={position}
      scale={[scale * 0.31, scale * 0.22, scale * 0.27]}
      rotation={[0.2 + index * 0.11, index * 0.7, index * 0.31]}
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
      <dodecahedronGeometry args={[1, 1]} />
      <meshStandardMaterial color={stonePalette[index % stonePalette.length]} roughness={0.88} />
      {selected && <mesh scale={1.18}><icosahedronGeometry args={[1, 1]} /><meshBasicMaterial color="#e7bd7d" wireframe /></mesh>}
    </mesh>
  );
}

function MovingHand({ target }: { target: MutableRefObject<THREE.Vector3> }) {
  const hand = useRef<THREE.Group>(null);
  const previous = useRef(new THREE.Vector3(1.05, 0.55, 1.48));
  useFrame((_, delta) => {
    if (!hand.current) return;
    const position = hand.current.position;
    const velocityX = target.current.x - previous.current.x;
    const velocityZ = target.current.z - previous.current.z;
    position.lerp(target.current, 1 - Math.exp(-delta * 15));
    hand.current.rotation.z = THREE.MathUtils.clamp(-0.22 - velocityX * 0.16, -0.48, 0.12);
    hand.current.rotation.x = THREE.MathUtils.clamp(velocityZ * 0.12, -0.18, 0.18);
    previous.current.copy(target.current);
  });
  return (
    <group ref={hand} position={[1.05, 0.55, 1.48]} rotation={[0, 0, -0.22]}>
      <mesh castShadow scale={[0.34, 0.12, 0.23]}>
        <capsuleGeometry args={[0.16, 0.38, 5, 10]} />
        <meshStandardMaterial color="#9b6549" roughness={0.78} />
      </mesh>
      {[-0.18, -0.06, 0.06, 0.18].map((x, i) => (
        <mesh key={i} position={[x, 0.025, -0.19]} rotation={[0.32, 0, x * 0.4]} castShadow>
          <capsuleGeometry args={[0.045, 0.2, 4, 8]} />
          <meshStandardMaterial color="#c18a68" roughness={0.76} />
        </mesh>
      ))}
    </group>
  );
}

function Amai({ airborne, airtimeTicks }: { airborne: boolean; airtimeTicks: number }) {
  const stone = useRef<THREE.Mesh>(null);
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
      <dodecahedronGeometry args={[0.3, 2]} />
      <meshStandardMaterial color="#d5ae72" roughness={0.82} metalness={0} />
    </mesh>
  );
}

function PlayingSurface({ phase, airtimeTicks, vana, selectedBankIds, onToss, onExtract, onSelectBank }: Props) {
  const gestureStart = useRef<number | null>(null);
  const handTarget = useRef(new THREE.Vector3(1.05, 0.55, 1.48));
  const airborne = phase === "ExtractionAirborne" || phase === "SweepAirborne";
  const canExtract = phase === "ExtractionAirborne";
  const canBank = phase === "SweepAirborne";
  const pit = vana.filter((item) => item.location === "Pit");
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
        <mesh position={[-0.12, 0.34, -0.04]} rotation={[-Math.PI / 2, 0, 0]} receiveShadow>
          <circleGeometry args={[1.42, 64]} />
          <meshStandardMaterial color="#35291f" roughness={1} />
        </mesh>
        <mesh position={[-0.12, 0.38, -0.04]} rotation={[-Math.PI / 2, 0, 0]} castShadow>
          <torusGeometry args={[1.44, 0.14, 16, 80]} />
          <meshStandardMaterial color="#b18b5f" roughness={0.9} />
        </mesh>
        <mesh position={[0, 0.43, 0]} rotation={[-Math.PI / 2, 0, 0]} onPointerDown={begin} onPointerMove={moveHand} onPointerUp={release}>
          <planeGeometry args={[5.45, 4.45]} />
          <meshBasicMaterial transparent opacity={0} />
        </mesh>
        {pit.map((item, index) => <Pebble key={item.id} item={item} index={index} held={false} selected={false} interactive={canExtract} onSelect={() => onExtract(item.id)} onHandMove={moveHand} />)}
        {held.map((item, index) => <Pebble key={item.id} item={item} index={index} held selected={selectedBankIds.includes(item.id)} interactive={canBank} onSelect={() => onSelectBank(item.id)} onHandMove={moveHand} />)}
        <Amai airborne={airborne} airtimeTicks={airtimeTicks} />
        <MovingHand target={handTarget} />
      </group>
      <ContactShadows position={[0, -0.16, 0]} opacity={0.42} scale={7} blur={2.5} far={3} />
    </>
  );
}

export function NhodoScene(props: Props) {
  return (
    <div className="nhodo-scene" data-testid="nhodo-scene" aria-label="Interactive three-dimensional Nhodo playing surface">
      <Canvas camera={{ position: [0, 5.2, 6.4], fov: 42 }} dpr={[1, 1.7]} shadows>
        <PlayingSurface {...props} />
      </Canvas>
      <div className="scene-hint" aria-hidden="true">
        {props.phase.startsWith("Awaiting") ? "PRESS & LIFT TO TOSS" : props.phase.endsWith("Airborne") ? "MOVE · SCOOP · CATCH" : "KEEP YOUR EYE ON AMAI"}
      </div>
    </div>
  );
}
