import { useRef, useMemo, forwardRef, useImperativeHandle } from 'react';
import { useFrame } from '@react-three/fiber';
import * as THREE from 'three';
import { interpolationBuffer } from '../systems/Interpolator';
import type { CombatVFXEvent } from '../store/vfxStore';

const MAX_LINES = 64;
const LINE_DURATION = 0.25; // seconds

interface ActiveLine {
  from: [number, number, number];
  to: [number, number, number];
  remaining: number; // seconds remaining
  team: number;
}

/** Handle type exposed to CombatVFX via ref */
export interface AttackLinesHandle {
  addAttackEvents: (events: CombatVFXEvent[]) => void;
}

const AttackLines = forwardRef<AttackLinesHandle>(function AttackLines(_props, ref) {
  const linesRef = useRef<THREE.LineSegments>(null);
  const activeLinesRef = useRef<ActiveLine[]>([]);

  // Pre-allocate buffers
  const positionsBuffer = useMemo(() => new Float32Array(MAX_LINES * 2 * 3), []);
  const colorsBuffer = useMemo(() => new Float32Array(MAX_LINES * 2 * 3), []);

  // Expose addAttackEvents to parent (CombatVFX) via ref
  useImperativeHandle(ref, () => ({
    addAttackEvents: (events: CombatVFXEvent[]) => {
      const interpolated = interpolationBuffer.getInterpolatedPositions();

      for (const evt of events) {
        if (evt.type !== 'unit_under_attack' && evt.type !== 'building_under_attack') continue;

        const attackerId = evt.data?.attacker_id as
          | { team: number; index: number }
          | undefined;
        if (!attackerId) continue;

        // Get attacker position from interpolation buffer
        const attackerKey = `${attackerId.team}_${attackerId.index}`;
        const attackerPos = interpolated.get(attackerKey);
        if (!attackerPos) continue;

        // Target position is in the event
        const targetPos = evt.position;

        activeLinesRef.current.push({
          from: [attackerPos.x, 0.4, attackerPos.y],
          to: targetPos,
          remaining: LINE_DURATION,
          team: attackerId.team,
        });

        // Cap active lines
        if (activeLinesRef.current.length > MAX_LINES) {
          activeLinesRef.current.shift();
        }
      }
    },
  }));

  useFrame((_, delta) => {
    if (!linesRef.current) return;

    const lines = activeLinesRef.current;

    // Decay lifetimes
    for (let i = lines.length - 1; i >= 0; i--) {
      lines[i].remaining -= delta;
      if (lines[i].remaining <= 0) {
        lines.splice(i, 1);
      }
    }

    // Update buffer geometry
    let vertexIndex = 0;

    for (const line of lines) {
      const alpha = line.remaining / LINE_DURATION; // 1.0 -> 0.0 fade

      // Team-tinted line color
      const r = line.team === 0 ? 0.3 : 1.0;
      const g = line.team === 0 ? 0.6 : 0.5;
      const b = line.team === 0 ? 1.0 : 0.2;

      // From vertex
      positionsBuffer[vertexIndex * 3] = line.from[0];
      positionsBuffer[vertexIndex * 3 + 1] = line.from[1];
      positionsBuffer[vertexIndex * 3 + 2] = line.from[2];

      colorsBuffer[vertexIndex * 3] = r * alpha;
      colorsBuffer[vertexIndex * 3 + 1] = g * alpha;
      colorsBuffer[vertexIndex * 3 + 2] = b * alpha;

      vertexIndex++;

      // To vertex
      positionsBuffer[vertexIndex * 3] = line.to[0];
      positionsBuffer[vertexIndex * 3 + 1] = line.to[1];
      positionsBuffer[vertexIndex * 3 + 2] = line.to[2];

      colorsBuffer[vertexIndex * 3] = r * alpha;
      colorsBuffer[vertexIndex * 3 + 1] = g * alpha;
      colorsBuffer[vertexIndex * 3 + 2] = b * alpha;

      vertexIndex++;
    }

    // Update attributes
    const posAttr = linesRef.current.geometry.getAttribute(
      'position',
    ) as THREE.BufferAttribute;
    posAttr.needsUpdate = true;

    const colorAttr = linesRef.current.geometry.getAttribute(
      'color',
    ) as THREE.BufferAttribute;
    colorAttr.needsUpdate = true;

    linesRef.current.geometry.setDrawRange(0, vertexIndex);
  });

  return (
    <lineSegments ref={linesRef}>
      <bufferGeometry>
        <bufferAttribute
          attach="attributes-position"
          args={[positionsBuffer, 3]}
          count={MAX_LINES * 2}
        />
        <bufferAttribute
          attach="attributes-color"
          args={[colorsBuffer, 3]}
          count={MAX_LINES * 2}
        />
      </bufferGeometry>
      <lineBasicMaterial
        vertexColors
        transparent
        opacity={0.8}
        blending={THREE.AdditiveBlending}
        depthWrite={false}
      />
    </lineSegments>
  );
});

export default AttackLines;
