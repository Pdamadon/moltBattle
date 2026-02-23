import { useRef, useMemo } from 'react';
import { useFrame } from '@react-three/fiber';
import * as THREE from 'three';
import { useGameStore } from '../store/gameStore';
import { interpolationBuffer } from '../systems/Interpolator';
import { UnitSnapshot } from '../types/protocol';
import { UNIT_GEOMETRIES } from '../meshes/unitGeometries';
import { deathDirectionCache } from '../systems/deathDirectionCache';

// Team colors
const TEAM_COLORS = {
  0: new THREE.Color(0x3b82f6), // Blue
  1: new THREE.Color(0xef4444), // Red
};

const DEAD_COLOR = new THREE.Color(0x666666); // Gray for dead units

// Scale units up so they're visible on the 96x96 map
const UNIT_SCALE = 3;

// Animation durations (seconds)
const DEATH_DURATION = 0.75; // shrink + topple over 0.75s
const SPAWN_DURATION = 0.3;  // scale up from zero over 0.3s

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
  // Death animation
  deathProgress: number;     // 0 = alive, 0..1 = dying, 1 = fully dead
  deathStartTime: number;    // performance.now() when death started
  deathToppleAngle: number;  // Direction to topple (radians, away from attacker)
  isDying: boolean;          // Whether death animation is in progress or complete
  // Spawn animation
  spawnProgress: number;     // 0..1, 1 = fully spawned
  spawnStartTime: number;    // performance.now() when spawn started
  isSpawning: boolean;       // Whether spawn animation is in progress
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
  // Reusable quaternions for death topple (yaw + tilt composition)
  const tempYawQuat = useMemo(() => new THREE.Quaternion(), []);
  const tempTiltQuat = useMemo(() => new THREE.Quaternion(), []);
  const tiltAxis = useMemo(() => new THREE.Vector3(1, 0, 0), []);
  const yawAxis = useMemo(() => new THREE.Vector3(0, 1, 0), []);

  const rotationSpeed = ROTATION_SPEEDS[unitType] ?? DEFAULT_ROTATION_SPEED;

  useFrame((_, delta) => {
    if (!meshRef.current) return;

    // Cap delta to avoid massive jumps after tab-away
    const dt = Math.min(delta, 0.1);
    const now = performance.now();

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
          // New unit -- start spawn animation
          state = {
            facingAngle: 0,
            lastVx: 0,
            lastVy: 0,
            deathProgress: 0,
            deathStartTime: 0,
            deathToppleAngle: 0,
            isDying: false,
            spawnProgress: 0,
            spawnStartTime: now,
            isSpawning: true,
          };
          unitStatesRef.current.set(key, state);
        }

        // --- Spawn animation ---
        if (state.isSpawning) {
          state.spawnProgress = Math.min(1, (now - state.spawnStartTime) / (SPAWN_DURATION * 1000));
          if (state.spawnProgress >= 1) {
            state.isSpawning = false;
          }
        }

        // --- Death transition detection ---
        if (!state.isDying && !unit.alive) {
          // Unit just died -- start death animation
          state.isDying = true;
          state.deathStartTime = now;
          state.deathProgress = 0;
          state.isSpawning = false; // Cancel any ongoing spawn

          // Read topple direction from deathDirectionCache (written by gameStore)
          const cachedAngle = deathDirectionCache.get(key);
          if (cachedAngle !== undefined) {
            state.deathToppleAngle = cachedAngle;
            deathDirectionCache.delete(key);
          } else {
            // Fallback: topple opposite to last velocity
            if (state.lastVx !== 0 || state.lastVy !== 0) {
              state.deathToppleAngle = Math.atan2(-state.lastVx, -state.lastVy);
            } else {
              // Deterministic angle from unit id
              const hash = ((unit.unit_id.team * 100 + unit.unit_id.index) * 2654435761) & 0xFFFFFFFF;
              state.deathToppleAngle = (hash / 0xFFFFFFFF) * Math.PI * 2;
            }
          }
        }

        // --- Death animation progress ---
        if (state.isDying) {
          state.deathProgress = Math.min(1, (now - state.deathStartTime) / (DEATH_DURATION * 1000));
        }

        // --- Facing rotation (only for alive, non-dying units) ---
        if (!state.isDying) {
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

          // Track last non-zero velocity for death fallback direction
          if (pos.vx !== 0 || pos.vy !== 0) {
            state.lastVx = pos.vx;
            state.lastVy = pos.vy;
          }
        }

        // --- Compute final transform ---
        if (state.isDying) {
          // Death animation: shrink + topple
          const eased = state.deathProgress * state.deathProgress; // quadratic ease-in

          // Scale: shrink from full to 20%
          const scale = UNIT_SCALE * (1 - eased * 0.8);

          // Topple: rotate around horizontal axis in the topple direction
          // First yaw to face topple direction, then tilt forward (fall over)
          const toppleAngle = eased * (Math.PI / 2); // max 90 degrees = fully fallen
          tempYawQuat.setFromAxisAngle(yawAxis, state.deathToppleAngle);
          tempTiltQuat.setFromAxisAngle(tiltAxis, toppleAngle);
          tempQuaternion.copy(tempYawQuat).multiply(tempTiltQuat);

          // Sink slightly as it falls
          const sinkY = eased * 0.15 * UNIT_SCALE;
          tempPosition.set(pos.x, 0.25 - sinkY, pos.y);
          tempScaleVec.set(scale, scale, scale);
          tempMatrix.compose(tempPosition, tempQuaternion, tempScaleVec);

          // Dead units render in gray
          tempColor.copy(DEAD_COLOR);
        } else if (state.isSpawning) {
          // Spawn animation: scale up from zero
          const eased = 1 - (1 - state.spawnProgress) * (1 - state.spawnProgress); // quadratic ease-out
          const scale = UNIT_SCALE * eased;

          tempEuler.set(0, state.facingAngle, 0);
          tempQuaternion.setFromEuler(tempEuler);
          tempPosition.set(pos.x, 0.25, pos.y);
          tempScaleVec.set(scale, scale, scale);
          tempMatrix.compose(tempPosition, tempQuaternion, tempScaleVec);

          // Team color during spawn
          tempColor.copy(TEAM_COLORS[unit.unit_id.team as 0 | 1] || TEAM_COLORS[0]);
        } else {
          // Normal alive unit
          tempEuler.set(0, state.facingAngle, 0);
          tempQuaternion.setFromEuler(tempEuler);
          tempPosition.set(pos.x, 0.25, pos.y);
          tempScaleVec.set(UNIT_SCALE, UNIT_SCALE, UNIT_SCALE);
          tempMatrix.compose(tempPosition, tempQuaternion, tempScaleVec);

          // Team color
          tempColor.copy(TEAM_COLORS[unit.unit_id.team as 0 | 1] || TEAM_COLORS[0]);
        }

        meshRef.current!.setMatrixAt(i, tempMatrix);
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
      // Normalize: lowercase + v1.0 backwards compat ("skirmisher" -> "marine")
      const raw = u.unit_type.toLowerCase();
      const unitType = raw === 'skirmisher' ? 'marine' : raw;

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
