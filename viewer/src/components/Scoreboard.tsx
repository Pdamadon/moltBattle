import { useGameStore } from '../store/gameStore';
import './Scoreboard.css';

export default function Scoreboard() {
  const buildingCounts = useGameStore((s) => s.buildingCounts);
  const tick = useGameStore((s) => s.tick);
  const matchEnded = useGameStore((s) => s.matchEnded);
  const winner = useGameStore((s) => s.winner);

  return (
    <div className="scoreboard">
      <div className="team team-a">
        <span className="team-label">Team A</span>
        <span className="vp">{buildingCounts[0]}</span>
      </div>
      <div className="center">
        <span className="tick">Tick {tick}</span>
        {matchEnded && winner !== null && (
          <span className="winner">
            Winner: Team {winner === 0 ? 'A' : 'B'}
          </span>
        )}
      </div>
      <div className="team team-b">
        <span className="vp">{buildingCounts[1]}</span>
        <span className="team-label">Team B</span>
      </div>
    </div>
  );
}
