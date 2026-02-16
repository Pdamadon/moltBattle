import { Html } from '@react-three/drei';
import { useGameStore } from '../store/gameStore';
import { getBuildingCenter } from './Buildings';

const UNIT_ABBREV: Record<string, string> = {
  Worker: 'Wkr',
  Marine: 'Mar',
  Marauder: 'Mrd',
  Tank: 'Tnk',
  Firebat: 'Fbt',
  Scout: 'Sct',
  Disruptor: 'Dis',
  Sniper: 'Snp',
};

export default function ProductionIndicators() {
  const productionQueues = useGameStore((s) => s.productionQueues);
  const buildings = useGameStore((s) => s.buildings);

  const indicators = Object.values(productionQueues)
    .filter((q) => q.queue.length > 0)
    .map((q) => {
      const building = buildings[q.building_id];
      if (!building) return null;
      const [cx, cy, cz] = getBuildingCenter(building);
      return { ...q, cx, cy: cy + 1.6, cz };
    })
    .filter((ind): ind is NonNullable<typeof ind> => ind !== null);

  return (
    <>
      {indicators.map((ind) => (
        <Html
          key={`prod_${ind.building_id}`}
          position={[ind.cx, ind.cy, ind.cz]}
          center
          distanceFactor={15}
          sprite
        >
          <div style={{ textAlign: 'center' }}>
            {/* Progress bar */}
            <div style={{
              width: 36,
              height: 3,
              background: '#1a202c',
              borderRadius: 1,
              overflow: 'hidden',
            }}>
              <div style={{
                width: `${ind.current_progress}%`,
                height: '100%',
                background: '#fbbf24',
              }} />
            </div>
            {/* Unit type label */}
            <div style={{
              fontSize: 7,
              color: '#e2e8f0',
              marginTop: 1,
              whiteSpace: 'nowrap',
            }}>
              {UNIT_ABBREV[ind.queue[0]] || ind.queue[0]?.substring(0, 3)}
              {ind.queue.length > 1 ? ` +${ind.queue.length - 1}` : ''}
            </div>
          </div>
        </Html>
      ))}
    </>
  );
}
