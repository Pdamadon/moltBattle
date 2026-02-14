import { useRef, useMemo } from 'react';
import { useFrame } from '@react-three/fiber';
import * as THREE from 'three';
import { useGameStore } from '../store/gameStore';
import { interpolationBuffer } from '../systems/Interpolator';
import { UnitSnapshot } from '../types/protocol';

// Geometry definitions for each unit type
const UNIT_GEOMETRIES = {
  tank: new THREE.BoxGeometry(0.7, 0.7, 0.9),
  skirmisher: new THREE.BoxGeometry(0.5, 0.5, 0.7),
  disruptor: new THREE.OctahedronGeometry(0.45),
  scout: new THREE.SphereGeometry(0.35, 16, 16),
};

// Team colors
const TEAM_COLORS = {
  0: new THREE.Color(0x3b82f6), // Blue
  1: new THREE.Color(0xef4444), // Red
};

const DEAD_COLOR = new THREE.Color(0x666666); // Gray for dead units

interface UnitTypeGroupProps {
  unitType: string;
  units: UnitSnapshot[];
}

function UnitTypeGroup({ unitType, units }: UnitTypeGroupProps) {
  const meshRef = useRef<THREE.InstancedMesh>(null);

  // Reusable objects to avoid GC pressure in useFrame
  const tempMatrix = useMemo(() => new THREE.Matrix4(), []);
  const tempColor = useMemo(() => new THREE.Color(), []);

  useFrame(() => {
    if (!meshRef.current) return;

    const interpolatedPositions = interpolationBuffer.getInterpolatedPositions();

    units.forEach((unit, i) => {
      const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
      const pos = interpolatedPositions.get(key);

      if (pos) {
        // Set position - y is up in Three.js, match grid coordinates
        tempMatrix.setPosition(pos.x, 0.5, pos.y);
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
      <meshStandardMaterial />
    </instancedMesh>
  );
}

export default function Units() {
  const units = useGameStore((s) => s.units);

  // Group units by type for instanced rendering
  const unitsByType = useMemo(() => {
    const groups: Record<string, UnitSnapshot[]> = {
      tank: [],
      skirmisher: [],
      disruptor: [],
      scout: [],
    };

    Object.values(units).forEach((u) => {
      if (groups[u.unit_type]) {
        groups[u.unit_type].push(u);
      }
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
