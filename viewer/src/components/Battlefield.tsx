import Units from './Units';
import ControlPoints from './ControlPoints';
import ResourceNodes from './ResourceNodes';

export default function Battlefield() {
  return (
    <group>
      <Units />
      <ControlPoints />
      <ResourceNodes />
    </group>
  );
}
