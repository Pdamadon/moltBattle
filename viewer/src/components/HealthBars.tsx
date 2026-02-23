import { useMemo, useRef } from 'react';
import { Html } from '@react-three/drei';
import { useFrame } from '@react-three/fiber';
import * as THREE from 'three';
import { useGameStore } from '../store/gameStore';
import { interpolationBuffer } from '../systems/Interpolator';
import { getBuildingCenter } from './Buildings';
import { UNIT_HEIGHTS } from '../meshes/unitGeometries';

// Must match UNIT_SCALE in Units.tsx
const UNIT_SCALE = 3;

interface UnitHealthBarProps {
  entityKey: string;
  hp: number;
  max_hp: number;
  heightOffset: number;
}

function UnitHealthBar({ entityKey, hp, max_hp, heightOffset }: UnitHealthBarProps) {
  const groupRef = useRef<THREE.Group>(null);

  useFrame(() => {
    if (!groupRef.current) return;
    const pos = interpolationBuffer.getInterpolatedPositions().get(entityKey);
    if (pos) {
      groupRef.current.position.set(pos.x, heightOffset, pos.y);
    }
  });

  const hpPercent = hp / max_hp;
  let color: string;
  if (hpPercent > 0.5) {
    color = '#48bb78'; // Green
  } else if (hpPercent > 0.25) {
    color = '#ecc94b'; // Yellow
  } else {
    color = '#fc8181'; // Red
  }

  return (
    <group ref={groupRef}>
      <Html center distanceFactor={15} sprite>
        <div
          style={{
            width: 40,
            height: 4,
            background: '#1a202c',
            borderRadius: 2,
            overflow: 'hidden',
          }}
        >
          <div
            style={{
              width: `${hpPercent * 100}%`,
              height: '100%',
              background: color,
              transition: 'width 0.1s, background 0.1s',
            }}
          />
        </div>
      </Html>
    </group>
  );
}

export default function HealthBars() {
  const units = useGameStore((s) => s.units);
  const buildings = useGameStore((s) => s.buildings);

  const unitEntities = useMemo(() => {
    const result: { key: string; hp: number; max_hp: number; unitType: string }[] = [];
    Object.values(units).forEach((unit) => {
      if (!unit.alive) return;
      const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
      const raw = unit.unit_type.toLowerCase();
      const unitType = raw === 'skirmisher' ? 'marine' : raw;
      result.push({ key, hp: unit.hp, max_hp: unit.max_hp, unitType });
    });
    return result;
  }, [units]);

  const buildingEntities = useMemo(() => {
    const result: { key: string; hp: number; max_hp: number; x: number; y: number; heightOffset: number }[] = [];
    Object.values(buildings).forEach((building) => {
      const [centerX, centerY, centerZ] = getBuildingCenter(building);
      const key = `building_${building.building_id}`;
      result.push({
        key,
        hp: building.hp,
        max_hp: building.max_hp,
        x: centerX,
        y: centerZ,
        heightOffset: centerY + 1.0,
      });
    });
    return result;
  }, [buildings]);

  return (
    <>
      {unitEntities.map((e) => (
        <UnitHealthBar
          key={e.key}
          entityKey={e.key}
          hp={e.hp}
          max_hp={e.max_hp}
          heightOffset={(UNIT_HEIGHTS[e.unitType] || 1.0) * UNIT_SCALE}
        />
      ))}
      {buildingEntities.map((e) => {
        const hpPercent = e.hp / e.max_hp;
        let color: string;
        if (hpPercent > 0.5) {
          color = '#48bb78';
        } else if (hpPercent > 0.25) {
          color = '#ecc94b';
        } else {
          color = '#fc8181';
        }

        return (
          <group key={e.key} position={[e.x, e.heightOffset, e.y]}>
            <Html center distanceFactor={15} sprite>
              <div
                style={{
                  width: 40,
                  height: 4,
                  background: '#1a202c',
                  borderRadius: 2,
                  overflow: 'hidden',
                }}
              >
                <div
                  style={{
                    width: `${hpPercent * 100}%`,
                    height: '100%',
                    background: color,
                    transition: 'width 0.1s, background 0.1s',
                  }}
                />
              </div>
            </Html>
          </group>
        );
      })}
    </>
  );
}
