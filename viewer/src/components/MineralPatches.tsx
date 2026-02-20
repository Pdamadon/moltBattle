// Mineral patches and gas geysers rendered at static positions
// Positions match src/simulation/setup.rs

export default function MineralPatches() {
  // Mirror function: mirror_x = 95 - x (for Team 1 resources)
  // All positions from setup.rs lines 170-266

  // Mineral patches (36 total - 6 per expansion * 3 expansions * 2 teams)
  const mineralPatches = [
    // Team 0 main base (high ground)
    [5, 44], [5, 46], [5, 48], [5, 50], [6, 45], [6, 49],
    // Team 1 main base (high ground, mirrored)
    [90, 44], [90, 46], [90, 48], [90, 50], [89, 45], [89, 49],
    // Team 0 natural expansion
    [19, 32], [19, 34], [19, 36], [19, 38], [20, 33], [20, 37],
    // Team 1 natural expansion (mirrored)
    [76, 32], [76, 34], [76, 36], [76, 38], [75, 33], [75, 37],
    // Team 0 third expansion
    [21, 68], [21, 70], [21, 72], [21, 74], [22, 69], [22, 73],
    // Team 1 third expansion (mirrored)
    [74, 68], [74, 70], [74, 72], [74, 74], [73, 69], [73, 73],
  ];

  // Gas geysers (6 total - 1 per expansion * 3 expansions * 2 teams)
  const gasGeysers = [
    // Team 0 main base
    [11, 46],
    // Team 1 main base (mirrored)
    [84, 46],
    // Team 0 natural expansion
    [25, 35],
    // Team 1 natural expansion (mirrored)
    [70, 35],
    // Team 0 third expansion
    [27, 71],
    // Team 1 third expansion (mirrored)
    [68, 71],
  ];

  return (
    <group>
      {/* Mineral patches - blue cones */}
      {mineralPatches.map(([x, y], index) => (
        <mesh
          key={`mineral-${index}`}
          position={[x, 0.4, y]}
          castShadow
          receiveShadow
        >
          <coneGeometry args={[0.4, 0.8, 5]} />
          <meshStandardMaterial
            color="#60a5fa"
            emissive="#3b82f6"
            emissiveIntensity={2.0}
            toneMapped={false}
          />
        </mesh>
      ))}

      {/* Gas geysers - green cylinders with vent ring */}
      {gasGeysers.map(([x, y], index) => (
        <group key={`gas-${index}`} position={[x, 0, y]}>
          {/* Main cylinder */}
          <mesh position={[0, 0.3, 0]} castShadow receiveShadow>
            <cylinderGeometry args={[0.3, 0.5, 0.6, 8]} />
            <meshStandardMaterial
              color="#34d399"
              emissive="#10b981"
              emissiveIntensity={2.5}
              toneMapped={false}
            />
          </mesh>

          {/* Vent ring indicator at base */}
          <mesh position={[0, 0.02, 0]} rotation={[-Math.PI / 2, 0, 0]}>
            <ringGeometry args={[0.5, 0.65, 16]} />
            <meshBasicMaterial
              color="#10b981"
              transparent
              opacity={0.6}
              toneMapped={false}
            />
          </mesh>
        </group>
      ))}
    </group>
  );
}
