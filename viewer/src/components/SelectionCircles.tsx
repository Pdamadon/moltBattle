import { useRef, useMemo } from 'react';
import { useFrame } from '@react-three/fiber';
import * as THREE from 'three';
import { useGameStore } from '../store/gameStore';
import { useViewerStore } from '../store/viewerStore';
import { interpolationBuffer } from '../systems/Interpolator';
import { UnitSnapshot } from '../types/protocol';

// Scale factor matching Units.tsx
const UNIT_SCALE = 3;

// Ring sizes per unit type (before UNIT_SCALE multiplication)
// Sized to match unit footprints: tanks largest, scouts smallest
const RING_SIZES: Record<string, { inner: number; outer: number }> = {
  worker:    { inner: 0.25, outer: 0.32 },
  marine:    { inner: 0.30, outer: 0.38 },
  marauder:  { inner: 0.40, outer: 0.50 },
  tank:      { inner: 0.50, outer: 0.62 },
  firebat:   { inner: 0.38, outer: 0.48 },
  scout:     { inner: 0.22, outer: 0.28 },
  disruptor: { inner: 0.32, outer: 0.40 },
  sniper:    { inner: 0.28, outer: 0.35 },
};

// Default ring size for unknown unit types
const DEFAULT_RING = { inner: 0.30, outer: 0.38 };

// Team colors (same as Units.tsx)
const TEAM_COLORS = {
  0: new THREE.Color(0x3b82f6), // Blue
  1: new THREE.Color(0xef4444), // Red
};

/**
 * Renders one InstancedMesh of rings for a specific unit type.
 * Each unit type needs its own mesh since RingGeometry sizes differ.
 */
function CircleTypeGroup({
  unitType,
  units,
}: {
  unitType: string;
  units: UnitSnapshot[];
}) {
  const ringRef = useRef<THREE.InstancedMesh>(null);
  const glowRef = useRef<THREE.InstancedMesh>(null);

  // Reusable temp objects (allocated once)
  const tempMatrix = useMemo(() => new THREE.Matrix4(), []);
  const tempColor = useMemo(() => new THREE.Color(), []);

  // Ring geometry: flat on XZ plane
  const ringSize = RING_SIZES[unitType] ?? DEFAULT_RING;
  const ringGeo = useMemo(() => {
    const geo = new THREE.RingGeometry(
      ringSize.inner * UNIT_SCALE,
      ringSize.outer * UNIT_SCALE,
      32,
    );
    geo.rotateX(-Math.PI / 2); // Lay flat on ground
    return geo;
  }, [ringSize]);

  // Outer glow ring: slightly larger, lower opacity
  const glowGeo = useMemo(() => {
    const glowOuter = ringSize.outer * 1.25;
    const glowInner = ringSize.outer * 0.95;
    const geo = new THREE.RingGeometry(
      glowInner * UNIT_SCALE,
      glowOuter * UNIT_SCALE,
      32,
    );
    geo.rotateX(-Math.PI / 2);
    return geo;
  }, [ringSize]);

  useFrame((state) => {
    if (!ringRef.current) return;

    const time = state.clock.getElapsedTime();
    const interpolatedPositions = interpolationBuffer.getInterpolatedPositions();

    // Subtle idle pulse: 3% scale oscillation
    const pulseFactor = 1.0 + 0.03 * Math.sin(time * 2);

    let visibleCount = 0;

    for (let i = 0; i < units.length; i++) {
      const unit = units[i];

      // Only render for alive units
      if (!unit.alive) continue;

      const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
      const pos = interpolatedPositions.get(key);
      if (!pos) continue;

      // Set position at ground level with slight Y offset to prevent z-fighting
      tempMatrix.makeScale(pulseFactor, 1, pulseFactor);
      tempMatrix.setPosition(pos.x, 0.02, pos.y);

      ringRef.current.setMatrixAt(visibleCount, tempMatrix);

      // Team color
      const teamColor = TEAM_COLORS[unit.unit_id.team as 0 | 1] ?? TEAM_COLORS[0];
      tempColor.copy(teamColor);
      ringRef.current.setColorAt(visibleCount, tempColor);

      // Glow ring at same position
      if (glowRef.current) {
        glowRef.current.setMatrixAt(visibleCount, tempMatrix);
        glowRef.current.setColorAt(visibleCount, tempColor);
      }

      visibleCount++;
    }

    // Update instance count to only render alive units
    ringRef.current.count = visibleCount;
    ringRef.current.instanceMatrix.needsUpdate = true;
    if (ringRef.current.instanceColor) {
      ringRef.current.instanceColor.needsUpdate = true;
    }

    if (glowRef.current) {
      glowRef.current.count = visibleCount;
      glowRef.current.instanceMatrix.needsUpdate = true;
      if (glowRef.current.instanceColor) {
        glowRef.current.instanceColor.needsUpdate = true;
      }
    }
  });

  return (
    <>
      {/* Main ring */}
      <instancedMesh ref={ringRef} args={[ringGeo, undefined, units.length]}>
        <meshBasicMaterial
          transparent
          opacity={0.6}
          depthWrite={false}
          side={THREE.DoubleSide}
          vertexColors
          polygonOffset
          polygonOffsetFactor={-1}
          polygonOffsetUnits={-1}
        />
      </instancedMesh>
      {/* Outer glow ring */}
      <instancedMesh ref={glowRef} args={[glowGeo, undefined, units.length]}>
        <meshBasicMaterial
          transparent
          opacity={0.15}
          depthWrite={false}
          side={THREE.DoubleSide}
          vertexColors
          polygonOffset
          polygonOffsetFactor={-1}
          polygonOffsetUnits={-1}
        />
      </instancedMesh>
    </>
  );
}

export default function SelectionCircles() {
  const units = useGameStore((s) => s.units);
  const perspective = useViewerStore((s) => s.perspective);

  // Filter units by perspective (team filtering)
  // and group by unit type for instanced rendering
  const circlesByType = useMemo(() => {
    const groups: Record<string, UnitSnapshot[]> = {};

    Object.values(units).forEach((u) => {
      // Team filtering: only show circles for the viewing team's units
      if (perspective === 'team_0' && u.unit_id.team !== 0) return;
      if (perspective === 'team_1' && u.unit_id.team !== 1) return;
      // 'full' perspective: show all

      // Normalize: lowercase + v1.0 compat ("skirmisher" -> "marine")
      const raw = u.unit_type.toLowerCase();
      const unitType = raw === 'skirmisher' ? 'marine' : raw;

      if (!groups[unitType]) {
        groups[unitType] = [];
      }
      groups[unitType].push(u);
    });

    return groups;
  }, [units, perspective]);

  return (
    <>
      {Object.entries(circlesByType).map(
        ([type, typeUnits]) =>
          typeUnits.length > 0 && (
            <CircleTypeGroup key={type} unitType={type} units={typeUnits} />
          ),
      )}
    </>
  );
}
