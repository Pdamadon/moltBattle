import Terrain from './Terrain';
import MineralPatches from './MineralPatches';
import Buildings from './Buildings';
import Units from './Units';
import ControlPoints from './ControlPoints';
import ResourceNodes from './ResourceNodes';
import HealthBars from './HealthBars';
import ProductionIndicators from './ProductionIndicators';

export default function Battlefield() {
  return (
    <group>
      <Terrain />
      <MineralPatches />
      <Buildings />
      <Units />
      <ControlPoints />
      <ResourceNodes />
      <HealthBars />
      <ProductionIndicators />
    </group>
  );
}
