import { useViewerStore } from '../store/viewerStore';
import { spectatorClient } from '../systems/WebSocketClient';
import './FogOfWar.css';

export default function FogOfWarToggle() {
  const perspective = useViewerStore((s) => s.perspective);
  const mode = useViewerStore((s) => s.mode);

  const handleChange = (p: 'full' | 'team_0' | 'team_1') => {
    useViewerStore.getState().setPerspective(p);

    if (mode === 'live') {
      // Reconnect with new perspective for live mode
      spectatorClient.changePerspective(p);
    }
    // For replay mode: perspective filter would require separate team exports
    // (accepted limitation for Phase 4: replays show full view only)
  };

  return (
    <div className="fog-toggle">
      <button
        className={perspective === 'full' ? 'active' : ''}
        onClick={() => handleChange('full')}
      >
        Full
      </button>
      <button
        className={perspective === 'team_0' ? 'active team-a' : 'team-a'}
        onClick={() => handleChange('team_0')}
      >
        Team A
      </button>
      <button
        className={perspective === 'team_1' ? 'active team-b' : 'team-b'}
        onClick={() => handleChange('team_1')}
      >
        Team B
      </button>
    </div>
  );
}
