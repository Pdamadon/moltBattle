import { useGameStore } from '../store/gameStore';
import { BuildingSnapshot } from '../types/protocol';
import { BuildingMesh, BUILDING_HEIGHTS, BUILDING_FOOTPRINTS } from '../meshes/buildingMeshes';

// Team colors
const TEAM_COLORS = ['#3b82f6', '#ef4444']; // Blue for team 0, Red for team 1

// Helper to get building center position for a given building
export function getBuildingCenter(building: BuildingSnapshot): [number, number, number] {
  const footprint = BUILDING_FOOTPRINTS[building.building_type];
  if (!footprint) {
    return [building.x, 0, building.y];
  }

  const centerX = building.x + footprint.w / 2;
  const centerY = building.y + footprint.h / 2;
  const height = BUILDING_HEIGHTS[building.building_type] || 1.0;

  return [centerX, height / 2, centerY];
}

export default function Buildings() {
  const buildings = useGameStore((s) => s.buildings);

  return (
    <group>
      {Object.values(buildings).map((building) => {
        const footprint = BUILDING_FOOTPRINTS[building.building_type];
        if (!footprint) return null;

        const centerX = building.x + footprint.w / 2;
        const centerZ = building.y + footprint.h / 2;

        const progress = building.is_constructing ? building.construction_progress : 100;
        const scaleY = progress / 100;

        const height = BUILDING_HEIGHTS[building.building_type] || 1.0;
        const heightOffset = (height / 2) * scaleY;

        const teamColor = TEAM_COLORS[building.team] || '#ffffff';
        const isConstructing = building.is_constructing;
        const opacity = isConstructing ? 0.7 : 1.0;

        return (
          <group
            key={building.building_id}
            position={[centerX, heightOffset, centerZ]}
            scale={[1, scaleY, 1]}
          >
            <BuildingMesh
              buildingType={building.building_type}
              teamColor={teamColor}
              isConstructing={isConstructing}
              opacity={opacity}
            />
          </group>
        );
      })}
    </group>
  );
}
