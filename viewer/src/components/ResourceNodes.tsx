import { useGameStore } from '../store/gameStore';

// Colors for resource nodes
const ACTIVE_COLOR = '#48bb78'; // Green
const DEPLETED_COLOR = '#4a5568'; // Dark gray

// Team colors for channeling indicator
const TEAM_COLORS = {
  0: '#3b82f6', // Blue
  1: '#ef4444', // Red
};

export default function ResourceNodes() {
  const resourceNodes = useGameStore((s) => s.resourceNodes);

  return (
    <>
      {Object.values(resourceNodes).map((node) => {
        const color = node.active ? ACTIVE_COLOR : DEPLETED_COLOR;
        const emissive = node.active ? ACTIVE_COLOR : '#000000';
        const emissiveIntensity = node.active ? 2.0 : 0;

        // Show channeling ring if a team is channeling
        const showChannelingRing = node.channeling_team !== null;
        const channelingColor =
          node.channeling_team !== null
            ? TEAM_COLORS[node.channeling_team as 0 | 1] || TEAM_COLORS[0]
            : '#ffffff';

        return (
          <group key={node.id} position={[node.x, 0, node.y]}>
            {/* Resource node cone */}
            <mesh position={[0, 0.5, 0]} castShadow receiveShadow>
              <coneGeometry args={[0.5, 1.0, 6]} />
              <meshStandardMaterial
                color={color}
                emissive={emissive}
                emissiveIntensity={emissiveIntensity}
                toneMapped={!node.active}
              />
            </mesh>

            {/* Channeling indicator ring at base */}
            {showChannelingRing && (
              <mesh position={[0, 0.02, 0]} rotation={[-Math.PI / 2, 0, 0]}>
                <ringGeometry args={[0.6, 0.8, 32]} />
                <meshBasicMaterial
                  color={channelingColor}
                  transparent
                  opacity={0.5}
                />
              </mesh>
            )}
          </group>
        );
      })}
    </>
  );
}
