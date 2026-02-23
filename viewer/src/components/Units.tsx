import { useRef, useMemo } from 'react';
import { useFrame } from '@react-three/fiber';
import * as THREE from 'three';
import { useGameStore } from '../store/gameStore';
import { interpolationBuffer } from '../systems/Interpolator';
import { UnitSnapshot } from '../types/protocol';
import { UNIT_GEOMETRIES } from '../meshes/unitGeometries';

// Team colors
const TEAM_COLORS = {
  0: new THREE.Color(0x3b82f6), // Blue
  1: new THREE.Color(0xef4444), // Red
};

const DEAD_COLOR = new THREE.Color(0x666666); // Gray for dead units

// Scale units up so they're visible on the 96x96 map
const UNIT_SCALE = 3;

// Size-based rotation speeds (radians per second) -- larger units rotate slower
const ROTATION_SPEEDS: Record<string, number> = {
  scout: 12.0,
  worker: 10.0,
  marine: 8.0,
  sniper: 7.0,
  firebat: 6.0,
  disruptor: 5.5,
  marauder: 5.0,
  tank: 3.5,
};

const DEFAULT_ROTATION_SPEED = 8.0;

// Per-unit animation state (mutable, stored in useRef to avoid re-renders)
interface UnitAnimState {
  facingAngle: number;  // Current facing direction (radians, Y-axis rotation)
  lastVx: number;       // Last non-zero vx
  lastVy: number;       // Last non-zero vy
}

/** Compute target facing angle from velocity. Returns null if velocity is near-zero. */
function velocityToAngle(vx: number, vy: number): number | null {
  const magSq = vx * vx + vy * vy;
  if (magSq < 0.0001) return null;
  // atan2 gives angle from +Z axis: vx maps to X, vy maps to Z in world space
  return Math.atan2(vx, vy);
}

/** Shortest angular distance, wrapped to [-PI, PI] */
function angleDelta(current: number, target: number): number {
  let delta = target - current;
  while (delta > Math.PI) delta -= Math.PI * 2;
  while (delta < -Math.PI) delta += Math.PI * 2;
  return delta;
}

/**
 * Update facing angle with snap threshold and size-based rotation speed.
 * Returns new facing angle.
 */
function updateFacing(
  current: number,
  target: number,
  dt: number,
  rotationSpeed: number,
  snapThreshold: number = Math.PI / 2, // >90 degrees = snap
): number {
  const delta = angleDelta(current, target);
  if (Math.abs(delta) > snapThreshold) {
    return target; // Snap for large direction changes
  }
  // Smooth rotation toward target
  const step = rotationSpeed * dt;
  if (Math.abs(delta) < step) return target;
  return current + Math.sign(delta) * step;
}

interface UnitTypeGroupProps {
  unitType: string;
  units: UnitSnapshot[];
}

function UnitTypeGroup({ unitType, units }: UnitTypeGroupProps) {
  const meshRef = useRef<THREE.InstancedMesh>(null);

  // Per-unit animation state (persists across frames without re-renders)
  const unitStatesRef = useRef<Map<string, UnitAnimState>>(new Map());

  // Reusable objects to avoid GC pressure in useFrame
  const tempMatrix = useMemo(() => new THREE.Matrix4(), []);
  const tempColor = useMemo(() => new THREE.Color(), []);
  const tempPosition = useMemo(() => new THREE.Vector3(), []);
  const tempQuaternion = useMemo(() => new THREE.Quaternion(), []);
  const tempScaleVec = useMemo(() => new THREE.Vector3(), []);
  const tempEuler = useMemo(() => new THREE.Euler(), []);

  const rotationSpeed = ROTATION_SPEEDS[unitType] ?? DEFAULT_ROTATION_SPEED;

  useFrame((_, delta) => {
    if (!meshRef.current) return;

    // Cap delta to avoid massive jumps after tab-away
    const dt = Math.min(delta, 0.1);

    const interpolatedPositions = interpolationBuffer.getInterpolatedPositions();
    const currentKeys = new Set<string>();

    units.forEach((unit, i) => {
      const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
      currentKeys.add(key);
      const pos = interpolatedPositions.get(key);

      if (pos) {
        // Look up or create per-unit animation state
        let state = unitStatesRef.current.get(key);
        if (!state) {
          state = { facingAngle: 0, lastVx: 0, lastVy: 0 };
          unitStatesRef.current.set(key, state);
        }

        // Compute target angle from velocity
        let targetAngle = velocityToAngle(pos.vx, pos.vy);

        if (targetAngle === null) {
          // Near-zero velocity: check for attack-target facing
          if (
            unit.activity === 'attacking' &&
            unit.activity_target != null &&
            typeof unit.activity_target === 'object'
          ) {
            const target = unit.activity_target as { x?: number; y?: number };
            if (typeof target.x === 'number' && typeof target.y === 'number') {
              targetAngle = Math.atan2(target.x - pos.x, target.y - pos.y);
            }
          }
          // If still null, hold last facing direction (no update)
        }

        // Update facing if we have a target angle
        if (targetAngle !== null) {
          state.facingAngle = updateFacing(
            state.facingAngle,
            targetAngle,
            dt,
            rotationSpeed,
          );
        }

        // Compose transform: position + rotation + scale
        tempEuler.set(0, state.facingAngle, 0);
        tempQuaternion.setFromEuler(tempEuler);
        tempPosition.set(pos.x, 0.25, pos.y);
        tempScaleVec.set(UNIT_SCALE, UNIT_SCALE, UNIT_SCALE);
        tempMatrix.compose(tempPosition, tempQuaternion, tempScaleVec);
        meshRef.current!.setMatrixAt(i, tempMatrix);

        // Set color based on alive status and team
        if (!unit.alive) {
          tempColor.copy(DEAD_COLOR);
        } else {
          tempColor.copy(TEAM_COLORS[unit.unit_id.team as 0 | 1] || TEAM_COLORS[0]);
        }
        meshRef.current!.setColorAt(i, tempColor);
      }
    });

    // Clean up stale animation states for units no longer present
    for (const key of unitStatesRef.current.keys()) {
      if (!currentKeys.has(key)) {
        unitStatesRef.current.delete(key);
      }
    }

    meshRef.current.instanceMatrix.needsUpdate = true;
    if (meshRef.current.instanceColor) {
      meshRef.current.instanceColor.needsUpdate = true;
    }
  });

  const geometry = UNIT_GEOMETRIES[unitType as keyof typeof UNIT_GEOMETRIES];

  return (
    <instancedMesh
      ref={meshRef}
      args={[geometry, undefined, units.length]}
      castShadow
      receiveShadow
    >
      <meshStandardMaterial vertexColors />
    </instancedMesh>
  );
}

export default function Units() {
  const units = useGameStore((s) => s.units);

  // Group units by type for instanced rendering
  const unitsByType = useMemo(() => {
    const groups: Record<string, UnitSnapshot[]> = {
      worker: [],
      marine: [],
      marauder: [],
      tank: [],
      firebat: [],
      scout: [],
      disruptor: [],
      sniper: [],
    };

    Object.values(units).forEach((u) => {
      // v1.0 backwards compatibility: map "skirmisher" -> "marine"
      const unitType = u.unit_type === 'skirmisher' ? 'marine' : u.unit_type;

      if (groups[unitType]) {
        groups[unitType].push(u);
      }
      // Silently ignore unknown unit types (future-proofing)
    });

    return groups;
  }, [units]);

  return (
    <>
      {Object.entries(unitsByType).map(
        ([type, typeUnits]) =>
          typeUnits.length > 0 && (
            <UnitTypeGroup key={type} unitType={type} units={typeUnits} />
          )
      )}
    </>
  );
}
