import Viewer from './components/Viewer';
import ConnectionPanel from './components/ConnectionPanel';
import ReplayControls from './components/ReplayControls';
import HUD from './components/HUD';

export default function App() {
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
