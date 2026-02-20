import { useGameStore } from '../store/gameStore';
import { BuildingSnapshot } from '../types/protocol';

// Building type geometries and footprints
const BUILDING_CONFIGS = {
  TownHall: { geometry: { type: 'box', args: [2.8, 2.0, 2.8] }, footprint: { w: 3, h: 3 } },
  Barracks: { geometry: { type: 'box', args: [2.8, 1.4, 1.8] }, footprint: { w: 3, h: 2 } },
  Armory: { geometry: { type: 'box', args: [2.8, 1.4, 1.8] }, footprint: { w: 3, h: 2 } },
  TechLab: { geometry: { type: 'box', args: [2.8, 1.6, 1.8] }, footprint: { w: 3, h: 2 } },
  Refinery: { geometry: { type: 'cylinder', args: [0.9, 0.9, 1.2, 8] }, footprint: { w: 2, h: 2 } },
  Turret: { geometry: { type: 'cone', args: [0.8, 1.8, 6] }, footprint: { w: 2, h: 2 } },
  SupplyDepot: { geometry: { type: 'box', args: [1.8, 1.0, 1.8] }, footprint: { w: 2, h: 2 } },
  Watchtower: { geometry: { type: 'cylinder', args: [0.5, 0.7, 2.2, 6] }, footprint: { w: 2, h: 2 } },
} as const;

// Team colors
const TEAM_COLORS = ['#3b82f6', '#ef4444']; // Blue for team 0, Red for team 1

// Helper to get building center position for a given building
export function getBuildingCenter(building: BuildingSnapshot): [number, number, number] {
  const config = BUILDING_CONFIGS[building.building_type as keyof typeof BUILDING_CONFIGS];
  if (!config) {
    return [building.x, 0, building.y];
  }

  const footprint = config.footprint;
  const centerX = building.x + footprint.w / 2;
  const centerY = building.y + footprint.h / 2;

  // Get geometry height for Y offset calculation
  const geometryHeight = config.geometry.type === 'box'
    ? config.geometry.args[1]
    : config.geometry.args[1]; // cylinder/cone use args[1] for height

  return [centerX, geometryHeight / 2, centerY];
}

export default function Buildings() {
  const buildings = useGameStore((s) => s.buildings);

  return (
    <group>
      {Object.values(buildings).map((building) => {
        const config = BUILDING_CONFIGS[building.building_type as keyof typeof BUILDING_CONFIGS];
        if (!config) {
          return null; // Unknown building type
        }

        const footprint = config.footprint;
        const centerX = building.x + footprint.w / 2;
        const centerY = building.y + footprint.h / 2;

        // Construction progress (0-100)
        const progress = building.is_constructing ? building.construction_progress : 100;
        const scaleY = progress / 100;

        // Get geometry height
        const geometryHeight = config.geometry.type === 'box'
          ? config.geometry.args[1]
          : config.geometry.args[1];

        // Height offset: align base to ground level
        const heightOffset = (geometryHeight / 2) * scaleY;

        // Team color
        const teamColor = TEAM_COLORS[building.team] || '#ffffff';

        // Construction state styling
        const isConstructing = building.is_constructing;
        const emissive = isConstructing ? '#fbbf24' : '#000000'; // Yellow glow when constructing
        const opacity = isConstructing ? 0.7 : 1.0;

        return (
          <mesh
            key={building.building_id}
            position={[centerX, heightOffset, centerY]}
            scale={[1, scaleY, 1]}
            castShadow
            receiveShadow
          >
            {config.geometry.type === 'box' && (
              <boxGeometry args={config.geometry.args as [number, number, number]} />
            )}
            {config.geometry.type === 'cylinder' && (
              <cylinderGeometry args={config.geometry.args as [number, number, number, number]} />
            )}
            {config.geometry.type === 'cone' && (
              <coneGeometry args={config.geometry.args as [number, number, number]} />
            )}
            <meshStandardMaterial
              color={teamColor}
              emissive={emissive}
              emissiveIntensity={isConstructing ? 0.5 : 0}
              transparent={isConstructing}
              opacity={opacity}
            />
          </mesh>
        );
      })}
    </group>
  );
}
