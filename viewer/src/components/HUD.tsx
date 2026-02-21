import { useGameStore } from '../store/gameStore';
import { useViewerStore } from '../store/viewerStore';
import Scoreboard from './Scoreboard';
import FogOfWarToggle from './FogOfWar';
import ArmySidebar from './ArmySidebar';
import KillFeed from './KillFeed';
import Minimap from './Minimap';
import './HUD.css';

export default function HUD() {
  const connected = useGameStore((s) => s.connected);
  const mode = useViewerStore((s) => s.mode);

  // Show HUD when connected (live) or in replay mode
  const visible = connected || mode === 'replay';

  if (!visible) return null;

  return (
    <div className="hud-container">
      <Scoreboard />
      <FogOfWarToggle />
      <ArmySidebar />
      <KillFeed />
      <Minimap />
    </div>
  );
}
