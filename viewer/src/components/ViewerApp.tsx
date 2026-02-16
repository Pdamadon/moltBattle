import Viewer from './Viewer';
import ConnectionPanel from './ConnectionPanel';
import ReplayControls from './ReplayControls';
import HUD from './HUD';

export default function ViewerApp() {
  return (
    <>
      {/* 3D Canvas - Full screen background */}
      <Viewer />

      {/* Overlay: Connection Panel - Top-left, visible when idle */}
      <ConnectionPanel />

      {/* Overlay: Replay Controls - Bottom, visible in replay mode */}
      <ReplayControls />

      {/* Overlay: HUD - Scoreboard and fog-of-war toggle */}
      <HUD />
    </>
  );
}
