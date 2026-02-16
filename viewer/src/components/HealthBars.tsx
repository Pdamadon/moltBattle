import { Html } from '@react-three/drei';
import { useGameStore } from '../store/gameStore';
import { interpolationBuffer } from '../systems/Interpolator';
import { useFrame } from '@react-three/fiber';
import { useState } from 'react';
import { getBuildingCenter } from './Buildings';

interface InterpolatedUnit {
  key: string;
  x: number;
  y: number;
  hp: number;
  max_hp: number;
  heightOffset: number;
}

export default function HealthBars() {
  const units = useGameStore((s) => s.units);
  const buildings = useGameStore((s) => s.buildings);
  const [interpolatedUnits, setInterpolatedUnits] = useState<InterpolatedUnit[]>([]);

  // Update positions every frame
  useFrame(() => {
    const interpolatedPositions = interpolationBuffer.getInterpolatedPositions();
    const updated: InterpolatedUnit[] = [];

    // Process units
    Object.values(units).forEach((unit) => {
      if (!unit.alive) return; // Don't render health bars for dead units

      const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
      const pos = interpolatedPositions.get(key);

      if (pos) {
        updated.push({
          key,
          x: pos.x,
          y: pos.y,
          hp: unit.hp,
          max_hp: unit.max_hp,
          heightOffset: 1.5, // Default height for units
        });
      }
    });

    // Process buildings
    Object.values(buildings).forEach((building) => {
      const [centerX, centerY, centerZ] = getBuildingCenter(building);
      const key = `building_${building.building_id}`;

      updated.push({
        key,
        x: centerX,
        y: centerZ, // Z is the Y coordinate in game space
        hp: building.hp,
        max_hp: building.max_hp,
        heightOffset: centerY + 1.0, // Building center height + offset
      });
    });

    setInterpolatedUnits(updated);
  });

  return (
    <>
      {interpolatedUnits.map((unit) => {
        const hpPercent = unit.hp / unit.max_hp;

        // Color based on HP percentage
        let color: string;
        if (hpPercent > 0.5) {
          color = '#48bb78'; // Green
        } else if (hpPercent > 0.25) {
          color = '#ecc94b'; // Yellow
        } else {
          color = '#fc8181'; // Red
        }

        return (
          <Html
            key={unit.key}
            position={[unit.x, unit.heightOffset, unit.y]}
            center
            distanceFactor={15}
            sprite
          >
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
        );
      })}
    </>
  );
}
