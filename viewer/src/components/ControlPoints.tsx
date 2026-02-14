import { useGameStore } from '../store/gameStore';

// Team colors for control points
const TEAM_COLORS = {
  0: '#3b82f6', // Blue
  1: '#ef4444', // Red
  uncaptured: '#a0aec0', // Gray
};

export default function ControlPoints() {
  const controlPoints = useGameStore((s) => s.controlPoints);

  return (
    <>
      {Object.values(controlPoints).map((cp) => {
        const color =
          cp.owner === null
            ? TEAM_COLORS.uncaptured
            : TEAM_COLORS[cp.owner as 0 | 1] || TEAM_COLORS.uncaptured;

        // Determine ring color with team tint and low opacity
        const ringColor =
          cp.owner === null
            ? TEAM_COLORS.uncaptured
            : TEAM_COLORS[cp.owner as 0 | 1] || TEAM_COLORS.uncaptured;

        return (
          <group key={cp.id} position={[cp.x, 0, cp.y]}>
            {/* Main control point cylinder */}
            <mesh position={[0, 0.15, 0]} castShadow receiveShadow>
              <cylinderGeometry args={[1.2, 1.2, 0.3, 32]} />
              <meshStandardMaterial color={color} />
            </mesh>

            {/* Capture radius indicator ring */}
            <mesh position={[0, 0.01, 0]} rotation={[-Math.PI / 2, 0, 0]}>
              <ringGeometry args={[1.8, 2.0, 32]} />
              <meshBasicMaterial
                color={ringColor}
                transparent
                opacity={0.2}
                side={2} // DoubleSide
              />
            </mesh>
          </group>
        );
      })}
    </>
  );
}
