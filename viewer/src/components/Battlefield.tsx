import Terrain from './Terrain';
import Units from './Units';
import ControlPoints from './ControlPoints';
import ResourceNodes from './ResourceNodes';
import HealthBars from './HealthBars';

export default function Battlefield() {
  return (
    <group>
      <Terrain />
      <Units />
      <ControlPoints />
      <ResourceNodes />
      <HealthBars />
    </group>
  );
}
