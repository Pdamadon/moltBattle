interface BuildingMeshProps {
  teamColor: string;
  isConstructing: boolean;
  opacity: number;
}

/** Material props for team-colored building parts. Constructing = Bloom glow. */
function teamMat(teamColor: string, isConstructing: boolean, opacity: number) {
  if (isConstructing) {
    return {
      color: teamColor,
      emissive: '#fbbf24',
      emissiveIntensity: 2.5,
      toneMapped: false,
      transparent: true,
      opacity,
    };
  }
  return { color: teamColor };
}

const ACCENT = '#444444';

// ─── 1. TownHall (3x3, tallest ~2.3) ────────────────────────────────
function TownHallMesh({ teamColor, isConstructing, opacity }: BuildingMeshProps) {
  const mat = teamMat(teamColor, isConstructing, opacity);
  return (
    <group>
      {/* Main structure */}
      <mesh position={[0, 0.8, 0]} castShadow receiveShadow>
        <boxGeometry args={[2.6, 1.6, 2.6]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Roof cone */}
      <mesh position={[0, 2.1, 0]} castShadow receiveShadow>
        <coneGeometry args={[1.0, 1.0, 4]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Door accent */}
      <mesh position={[0, 0.4, 1.35]}>
        <boxGeometry args={[0.6, 0.8, 0.1]} />
        <meshStandardMaterial color={ACCENT} />
      </mesh>
    </group>
  );
}

// ─── 2. Barracks (3x2, ~1.35) ───────────────────────────────────────
function BarracksMesh({ teamColor, isConstructing, opacity }: BuildingMeshProps) {
  const mat = teamMat(teamColor, isConstructing, opacity);
  return (
    <group>
      {/* Main */}
      <mesh position={[0, 0.6, 0]} castShadow receiveShadow>
        <boxGeometry args={[2.6, 1.2, 1.6]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Roof overhang */}
      <mesh position={[0, 1.25, 0]} castShadow receiveShadow>
        <boxGeometry args={[2.8, 0.1, 1.8]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Door accent */}
      <mesh position={[0, 0.5, 0.85]}>
        <boxGeometry args={[0.8, 1.0, 0.1]} />
        <meshStandardMaterial color={ACCENT} />
      </mesh>
    </group>
  );
}

// ─── 3. Armory (3x2, ~1.8) ──────────────────────────────────────────
function ArmoryMesh({ teamColor, isConstructing, opacity }: BuildingMeshProps) {
  const mat = teamMat(teamColor, isConstructing, opacity);
  return (
    <group>
      {/* Main */}
      <mesh position={[0, 0.65, 0]} castShadow receiveShadow>
        <boxGeometry args={[2.6, 1.3, 1.6]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Angled roof */}
      <mesh position={[0, 1.37, 0]} rotation={[0.17, 0, 0]} castShadow receiveShadow>
        <boxGeometry args={[2.4, 0.15, 1.4]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Chimney */}
      <mesh position={[0.9, 1.55, -0.4]} castShadow>
        <cylinderGeometry args={[0.15, 0.15, 0.5, 8]} />
        <meshStandardMaterial color={ACCENT} />
      </mesh>
    </group>
  );
}

// ─── 4. TechLab (3x2, ~2.2) ─────────────────────────────────────────
function TechLabMesh({ teamColor, isConstructing, opacity }: BuildingMeshProps) {
  const mat = teamMat(teamColor, isConstructing, opacity);
  return (
    <group>
      {/* Main */}
      <mesh position={[0, 0.7, 0]} castShadow receiveShadow>
        <boxGeometry args={[2.4, 1.4, 1.6]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Dome */}
      <mesh position={[0, 1.4, 0]} scale={[1, 0.5, 1]} castShadow receiveShadow>
        <sphereGeometry args={[0.5, 12, 8]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Antenna 1 */}
      <mesh position={[0.9, 1.8, 0.6]} castShadow>
        <cylinderGeometry args={[0.04, 0.04, 0.8, 6]} />
        <meshStandardMaterial color={ACCENT} />
      </mesh>
      {/* Antenna 2 */}
      <mesh position={[-0.9, 1.7, -0.6]} castShadow>
        <cylinderGeometry args={[0.04, 0.04, 0.6, 6]} />
        <meshStandardMaterial color={ACCENT} />
      </mesh>
    </group>
  );
}

// ─── 5. Refinery (2x2, ~1.0) ────────────────────────────────────────
function RefineryMesh({ teamColor, isConstructing, opacity }: BuildingMeshProps) {
  const mat = teamMat(teamColor, isConstructing, opacity);
  return (
    <group>
      {/* Main tank */}
      <mesh position={[0, 0.5, 0]} castShadow receiveShadow>
        <cylinderGeometry args={[0.8, 0.8, 1.0, 12]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Secondary tank */}
      <mesh position={[0.6, 0.4, 0.4]} castShadow receiveShadow>
        <cylinderGeometry args={[0.4, 0.4, 0.8, 10]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Pipe 1 */}
      <mesh position={[0.3, 0.7, 0.2]} rotation={[0, 0, Math.PI / 2]} castShadow>
        <cylinderGeometry args={[0.05, 0.05, 0.5, 6]} />
        <meshStandardMaterial color={ACCENT} />
      </mesh>
      {/* Pipe 2 */}
      <mesh position={[0.3, 0.35, 0.2]} rotation={[0, 0, Math.PI / 2]} castShadow>
        <cylinderGeometry args={[0.05, 0.05, 0.5, 6]} />
        <meshStandardMaterial color={ACCENT} />
      </mesh>
    </group>
  );
}

// ─── 6. Turret (2x2, ~0.8) ──────────────────────────────────────────
function TurretMesh({ teamColor, isConstructing, opacity }: BuildingMeshProps) {
  const mat = teamMat(teamColor, isConstructing, opacity);
  return (
    <group>
      {/* Base platform */}
      <mesh position={[0, 0.15, 0]} castShadow receiveShadow>
        <cylinderGeometry args={[0.9, 0.9, 0.3, 10]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Turret housing */}
      <mesh position={[0, 0.55, 0]} castShadow receiveShadow>
        <cylinderGeometry args={[0.4, 0.4, 0.5, 8]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Barrel */}
      <mesh position={[0, 0.6, 0.4]} rotation={[Math.PI / 6, 0, 0]} castShadow>
        <cylinderGeometry args={[0.06, 0.06, 0.6, 6]} />
        <meshStandardMaterial color={ACCENT} />
      </mesh>
    </group>
  );
}

// ─── 7. SupplyDepot (2x2, ~1.1) ─────────────────────────────────────
function SupplyDepotMesh({ teamColor, isConstructing, opacity }: BuildingMeshProps) {
  const mat = teamMat(teamColor, isConstructing, opacity);
  return (
    <group>
      {/* Crate left */}
      <mesh position={[-0.4, 0.35, 0]} castShadow receiveShadow>
        <boxGeometry args={[0.75, 0.7, 0.8]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Crate right */}
      <mesh position={[0.4, 0.35, 0]} castShadow receiveShadow>
        <boxGeometry args={[0.75, 0.7, 0.8]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Small crate on top */}
      <mesh position={[0.15, 0.9, 0.1]} castShadow receiveShadow>
        <boxGeometry args={[0.5, 0.4, 0.5]} />
        <meshStandardMaterial {...mat} />
      </mesh>
    </group>
  );
}

// ─── 8. Watchtower (2x2, ~1.85) ─────────────────────────────────────
function WatchtowerMesh({ teamColor, isConstructing, opacity }: BuildingMeshProps) {
  const mat = teamMat(teamColor, isConstructing, opacity);
  return (
    <group>
      {/* Base */}
      <mesh position={[0, 0.15, 0]} castShadow receiveShadow>
        <boxGeometry args={[1.0, 0.3, 1.0]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Tower shaft */}
      <mesh position={[0, 0.95, 0]} castShadow receiveShadow>
        <boxGeometry args={[0.4, 1.6, 0.4]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Platform */}
      <mesh position={[0, 1.75, 0]} castShadow receiveShadow>
        <boxGeometry args={[0.8, 0.1, 0.8]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Railing posts */}
      <mesh position={[0.35, 1.9, 0.35]} castShadow>
        <cylinderGeometry args={[0.03, 0.03, 0.2, 4]} />
        <meshStandardMaterial color={ACCENT} />
      </mesh>
      <mesh position={[-0.35, 1.9, 0.35]} castShadow>
        <cylinderGeometry args={[0.03, 0.03, 0.2, 4]} />
        <meshStandardMaterial color={ACCENT} />
      </mesh>
      <mesh position={[0.35, 1.9, -0.35]} castShadow>
        <cylinderGeometry args={[0.03, 0.03, 0.2, 4]} />
        <meshStandardMaterial color={ACCENT} />
      </mesh>
      <mesh position={[-0.35, 1.9, -0.35]} castShadow>
        <cylinderGeometry args={[0.03, 0.03, 0.2, 4]} />
        <meshStandardMaterial color={ACCENT} />
      </mesh>
    </group>
  );
}

// ─── Fallback (unknown building type) ────────────────────────────────
function FallbackMesh({ teamColor, isConstructing, opacity }: BuildingMeshProps) {
  const mat = teamMat(teamColor, isConstructing, opacity);
  return (
    <mesh castShadow receiveShadow>
      <boxGeometry args={[1.5, 1.0, 1.5]} />
      <meshStandardMaterial {...mat} />
    </mesh>
  );
}

// ─── Height and footprint constants ──────────────────────────────────

export const BUILDING_HEIGHTS: Record<string, number> = {
  TownHall: 2.3,
  Barracks: 1.35,
  Armory: 1.8,
  TechLab: 2.2,
  Refinery: 1.0,
  Turret: 0.8,
  SupplyDepot: 1.1,
  Watchtower: 1.85,
};

export const BUILDING_FOOTPRINTS: Record<string, { w: number; h: number }> = {
  TownHall: { w: 3, h: 3 },
  Barracks: { w: 3, h: 2 },
  Armory: { w: 3, h: 2 },
  TechLab: { w: 3, h: 2 },
  Refinery: { w: 2, h: 2 },
  Turret: { w: 2, h: 2 },
  SupplyDepot: { w: 2, h: 2 },
  Watchtower: { w: 2, h: 2 },
};

// ─── Dispatcher component ────────────────────────────────────────────

export function BuildingMesh({
  buildingType,
  teamColor,
  isConstructing,
  opacity,
}: {
  buildingType: string;
  teamColor: string;
  isConstructing: boolean;
  opacity: number;
}) {
  switch (buildingType) {
    case 'TownHall':
      return <TownHallMesh teamColor={teamColor} isConstructing={isConstructing} opacity={opacity} />;
    case 'Barracks':
      return <BarracksMesh teamColor={teamColor} isConstructing={isConstructing} opacity={opacity} />;
    case 'Armory':
      return <ArmoryMesh teamColor={teamColor} isConstructing={isConstructing} opacity={opacity} />;
    case 'TechLab':
      return <TechLabMesh teamColor={teamColor} isConstructing={isConstructing} opacity={opacity} />;
    case 'Refinery':
      return <RefineryMesh teamColor={teamColor} isConstructing={isConstructing} opacity={opacity} />;
    case 'Turret':
      return <TurretMesh teamColor={teamColor} isConstructing={isConstructing} opacity={opacity} />;
    case 'SupplyDepot':
      return <SupplyDepotMesh teamColor={teamColor} isConstructing={isConstructing} opacity={opacity} />;
    case 'Watchtower':
      return <WatchtowerMesh teamColor={teamColor} isConstructing={isConstructing} opacity={opacity} />;
    default:
      return <FallbackMesh teamColor={teamColor} isConstructing={isConstructing} opacity={opacity} />;
  }
}
