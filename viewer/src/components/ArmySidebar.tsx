import { useMemo } from 'react';
import { useGameStore } from '../store/gameStore';
import './ArmySidebar.css';

const UNIT_TYPES = [
  'Worker',
  'Marine',
  'Marauder',
  'Tank',
  'Firebat',
  'Scout',
  'Disruptor',
  'Sniper',
  'Medic',
];

export default function ArmySidebar() {
  const units = useGameStore((s) => s.units);
  const minerals = useGameStore((s) => s.minerals);
  const gas = useGameStore((s) => s.gas);
  const supplyUsed = useGameStore((s) => s.supplyUsed);
  const supplyCap = useGameStore((s) => s.supplyCap);

  const counts = useMemo(() => {
    const result: Record<string, [number, number]> = {};
    for (const type of UNIT_TYPES) {
      result[type] = [0, 0];
    }
    for (const unit of Object.values(units)) {
      if (!unit.alive) continue;
      // Normalize: capitalize first letter (replay=PascalCase, live=lowercase)
      const raw = unit.unit_type;
      const type = raw.charAt(0).toUpperCase() + raw.slice(1).toLowerCase();
      if (result[type]) {
        result[type][unit.unit_id.team]++;
      }
    }
    return result;
  }, [units]);

  return (
    <div className="army-sidebar">
      <div className="army-resources">
        <span>M: {minerals}</span>
        <span>G: {gas}</span>
        <span>S: {supplyUsed}/{supplyCap}</span>
      </div>
      <div className="army-header">
        <span className="team-a-label">A</span>
        <span className="type-label">Unit</span>
        <span className="team-b-label">B</span>
      </div>
      {UNIT_TYPES.map((type) => {
        const [t0, t1] = counts[type] || [0, 0];
        if (t0 === 0 && t1 === 0) return null;
        return (
          <div key={type} className="army-row">
            <span className="count team-a">{t0}</span>
            <span className="unit-label">{type}</span>
            <span className="count team-b">{t1}</span>
          </div>
        );
      })}
    </div>
  );
}
