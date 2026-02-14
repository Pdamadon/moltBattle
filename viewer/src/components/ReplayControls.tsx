import { useViewerStore } from '../store/viewerStore';
import { replayPlayer } from '../systems/ReplayPlayer';

export default function ReplayControls() {
  const mode = useViewerStore((state) => state.mode);
  const isPaused = useViewerStore((state) => state.isPaused);
  const playbackSpeed = useViewerStore((state) => state.playbackSpeed);
  const replayTick = useViewerStore((state) => state.replayTick);
  const replayMaxTick = useViewerStore((state) => state.replayMaxTick);
  const togglePause = useViewerStore((state) => state.togglePause);
  const setPlaybackSpeed = useViewerStore((state) => state.setPlaybackSpeed);

  // Only show in replay mode
  if (mode !== 'replay') {
    return null;
  }

  const handleSeek = (e: React.ChangeEvent<HTMLInputElement>) => {
    const targetTick = parseInt(e.target.value, 10);
    replayPlayer.seekToTick(targetTick);
  };

  const handleSpeedChange = (speed: number) => {
    setPlaybackSpeed(speed);
  };

  const metadata = replayPlayer.metadata;

  return (
    <div style={styles.container}>
      <div style={styles.content}>
        {/* Play/Pause */}
        <button onClick={togglePause} style={styles.button}>
          {isPaused ? '▶' : '⏸'}
        </button>

        {/* Speed Controls */}
        <div style={styles.speedControls}>
          <span style={styles.label}>Speed:</span>
          {[0.5, 1, 2, 4].map((speed) => (
            <button
              key={speed}
              onClick={() => handleSpeedChange(speed)}
              style={{
                ...styles.speedButton,
                ...(playbackSpeed === speed ? styles.speedButtonActive : {}),
              }}
            >
              {speed}x
            </button>
          ))}
        </div>

        {/* Timeline Scrubber */}
        <div style={styles.timelineContainer}>
          <input
            type="range"
            min={0}
            max={replayMaxTick}
            value={replayTick}
            onChange={handleSeek}
            style={styles.timeline}
          />
          <span style={styles.tickDisplay}>
            Tick {replayTick} / {replayMaxTick}
          </span>
        </div>

        {/* Match Info */}
        {metadata && (
          <div style={styles.matchInfo}>
            <span style={styles.teamName}>{metadata.team_names[0]}</span>
            <span style={styles.score}>
              {metadata.final_vp[0]} - {metadata.final_vp[1]}
            </span>
            <span style={styles.teamName}>{metadata.team_names[1]}</span>
            {metadata.winner !== null && (
              <span style={styles.winner}>
                Winner: Team {metadata.winner}
              </span>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

const styles: Record<string, React.CSSProperties> = {
  container: {
    position: 'fixed',
    bottom: 0,
    left: 0,
    right: 0,
    height: '60px',
    backgroundColor: 'rgba(0, 0, 0, 0.85)',
    color: 'white',
    zIndex: 1000,
    display: 'flex',
    alignItems: 'center',
    justifyContent: 'center',
  },
  content: {
    display: 'flex',
    alignItems: 'center',
    gap: '20px',
    width: '100%',
    maxWidth: '1400px',
    padding: '0 20px',
  },
  button: {
    backgroundColor: '#4a5568',
    color: 'white',
    border: 'none',
    borderRadius: '4px',
    padding: '8px 16px',
    cursor: 'pointer',
    fontSize: '18px',
    fontWeight: 'bold',
  },
  speedControls: {
    display: 'flex',
    alignItems: 'center',
    gap: '8px',
  },
  label: {
    fontSize: '14px',
    color: '#cbd5e0',
  },
  speedButton: {
    backgroundColor: '#2d3748',
    color: 'white',
    border: '1px solid #4a5568',
    borderRadius: '4px',
    padding: '4px 12px',
    cursor: 'pointer',
    fontSize: '12px',
  },
  speedButtonActive: {
    backgroundColor: '#4299e1',
    borderColor: '#4299e1',
  },
  timelineContainer: {
    display: 'flex',
    alignItems: 'center',
    gap: '12px',
    flex: 1,
  },
  timeline: {
    flex: 1,
    height: '6px',
    cursor: 'pointer',
  },
  tickDisplay: {
    fontSize: '14px',
    color: '#cbd5e0',
    minWidth: '140px',
    textAlign: 'right',
  },
  matchInfo: {
    display: 'flex',
    alignItems: 'center',
    gap: '12px',
    fontSize: '14px',
    borderLeft: '1px solid #4a5568',
    paddingLeft: '20px',
  },
  teamName: {
    fontWeight: 'bold',
    color: '#e2e8f0',
  },
  score: {
    fontFamily: 'monospace',
    fontSize: '16px',
    color: '#48bb78',
  },
  winner: {
    marginLeft: '8px',
    padding: '2px 8px',
    backgroundColor: '#48bb78',
    color: 'white',
    borderRadius: '4px',
    fontSize: '12px',
    fontWeight: 'bold',
  },
};
