import Terrain from './Terrain';
import MineralPatches from './MineralPatches';
import Buildings from './Buildings';
import Units from './Units';
import ResourceNodes from './ResourceNodes';
import HealthBars from './HealthBars';
import ProductionIndicators from './ProductionIndicators';
import CombatVFX from './CombatVFX';

export default function Battlefield() {
  return (
    <group>
      <Terrain />
      <MineralPatches />
      <Buildings />
      <Units />
      <ResourceNodes />
      <HealthBars />
      <ProductionIndicators />
      <CombatVFX />
    </group>
  );
}
