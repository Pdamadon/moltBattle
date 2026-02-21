import { useEffect } from 'react';
import { useViewerStore } from '../store/viewerStore';
import { useGameStore } from '../store/gameStore';
import { replayPlayer } from '../systems/ReplayPlayer';
import './ReplayControls.css';

const SPEED_OPTIONS = [1, 2, 4, 8];
const SEEK_STEP = 50;

function formatTime(tick: number): string {
  const seconds = Math.floor(tick / 10);
  const minutes = Math.floor(seconds / 60);
  const secs = seconds % 60;
  return `${minutes}:${secs.toString().padStart(2, '0')}`;
}

export default function ReplayControls() {
  const mode = useViewerStore((s) => s.mode);
  const isPaused = useViewerStore((s) => s.isPaused);
  const playbackSpeed = useViewerStore((s) => s.playbackSpeed);
  const replayTick = useViewerStore((s) => s.replayTick);
  const replayMaxTick = useViewerStore((s) => s.replayMaxTick);
  const togglePause = useViewerStore((s) => s.togglePause);
  const setPlaybackSpeed = useViewerStore((s) => s.setPlaybackSpeed);

  const matchEnded = useGameStore((s) => s.matchEnded);
  const winner = useGameStore((s) => s.winner);
  const winReason = useGameStore((s) => s.winReason);

  // Keyboard shortcuts
  useEffect(() => {
    if (mode !== 'replay') return;

    const handleKeyDown = (e: KeyboardEvent) => {
      // Ignore if user is typing in an input
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;

      switch (e.code) {
        case 'Space':
          e.preventDefault();
          togglePause();
          break;
        case 'ArrowLeft':
          e.preventDefault();
          replayPlayer.seekToTick(Math.max(0, useViewerStore.getState().replayTick - SEEK_STEP));
          break;
        case 'ArrowRight':
          e.preventDefault();
          replayPlayer.seekToTick(
            Math.min(useViewerStore.getState().replayMaxTick, useViewerStore.getState().replayTick + SEEK_STEP)
          );
          break;
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [mode, togglePause]);

  // Only show in replay mode
  if (mode !== 'replay') {
    return null;
  }

  const handleSeek = (e: React.ChangeEvent<HTMLInputElement>) => {
    const targetTick = parseInt(e.target.value, 10);
    replayPlayer.seekToTick(targetTick);
  };

  const metadata = replayPlayer.metadata;

  // Determine match outcome display
  let outcomeElement: React.ReactNode = null;
  if (matchEnded) {
    if (winner !== null) {
      const winnerName = metadata?.team_names[winner] ?? `Team ${winner === 0 ? 'A' : 'B'}`;
      outcomeElement = (
        <span className="match-outcome win">{winnerName} Wins</span>
      );
    } else {
      outcomeElement = (
        <span className="match-outcome draw">Draw</span>
      );
    }
  }

  return (
    <div className="replay-controls">
      <div className="replay-controls-content">
        {/* Play/Pause */}
        <button className="replay-btn" onClick={togglePause}>
          {isPaused ? '\u25B6' : '\u23F8'}
        </button>

        {/* Speed Controls */}
        <div className="speed-controls">
          <span className="speed-label">Speed:</span>
          {SPEED_OPTIONS.map((speed) => (
            <button
              key={speed}
              className={`speed-btn${playbackSpeed === speed ? ' active' : ''}`}
              onClick={() => setPlaybackSpeed(speed)}
            >
              {speed}x
            </button>
          ))}
        </div>

        {/* Timeline Scrubber */}
        <div className="timeline-container">
          <input
            type="range"
            className="timeline-slider"
            min={0}
            max={replayMaxTick}
            value={replayTick}
            onChange={handleSeek}
          />
          <span className="time-display">
            {formatTime(replayTick)} / {formatTime(replayMaxTick)}
            <span className="tick-count"> (T{replayTick})</span>
          </span>
        </div>

        {/* Match Info */}
        {metadata && (
          <div className="match-info">
            <span className="team-name">{metadata.team_names[0]}</span>
            <span className="match-vs">
              {winReason || 'vs'}
            </span>
            <span className="team-name">{metadata.team_names[1]}</span>
            {outcomeElement}
          </div>
        )}
      </div>
    </div>
  );
}
