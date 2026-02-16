import Terrain from './Terrain';
import Buildings from './Buildings';
import Units from './Units';
import ControlPoints from './ControlPoints';
import ResourceNodes from './ResourceNodes';
import HealthBars from './HealthBars';

export default function Battlefield() {
  return (
    <group>
      <Terrain />
      <Buildings />
      <Units />
      <ControlPoints />
      <ResourceNodes />
      <HealthBars />
    </group>
  );
}
