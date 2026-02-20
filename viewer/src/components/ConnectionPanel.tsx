import { useState, useEffect } from 'react';
import { useGameStore } from '../store/gameStore';
import { useViewerStore } from '../store/viewerStore';
import { spectatorClient } from '../systems/WebSocketClient';
import { replayPlayer } from '../systems/ReplayPlayer';

export default function ConnectionPanel() {
  const connected = useGameStore((state) => state.connected);
  const mode = useViewerStore((state) => state.mode);

  // Live spectate form state
  const [serverUrl, setServerUrl] = useState('ws://localhost:3030/spectate');
  const [matchId, setMatchId] = useState('');
  const [perspective, setPerspective] = useState<'full' | 'team_0' | 'team_1'>('full');

  // Replay loading/error state
  const [replayError, setReplayError] = useState<string | null>(null);
  const [replayLoading, setReplayLoading] = useState(false);

  // Auto-load replay from ?replay=<url> URL parameter
  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    const replayUrl = params.get('replay');
    if (replayUrl) {
      (async () => {
        setReplayLoading(true);
        setReplayError(null);
        try {
          await replayPlayer.loadFromUrl(replayUrl);
          replayPlayer.start();
        } catch (err) {
          console.error('[ConnectionPanel] Failed to load replay from URL:', err);
          const message = err instanceof Error ? err.message : 'Unknown error';
          setReplayError(`Failed to load replay from URL: ${message}`);
        } finally {
          setReplayLoading(false);
        }
      })();
    }
  }, []);

  // Hide panel when connected to live match or replay is loaded
  if (connected || mode === 'replay') {
    return null;
  }

  const handleConnect = () => {
    if (!matchId.trim()) {
      setReplayError('Please enter a Match ID');
      return;
    }
    setReplayError(null);
    spectatorClient.connect(serverUrl, matchId, perspective);
  };

  const handleFileSelect = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;

    setReplayLoading(true);
    setReplayError(null);
    try {
      await replayPlayer.loadFromFile(file);
      replayPlayer.start();
    } catch (err) {
      console.error('[ConnectionPanel] Failed to load replay:', err);
      const message = err instanceof Error ? err.message : 'Unknown error';
      setReplayError(`Failed to load replay: ${message}. Check the file format and try again.`);
    } finally {
      setReplayLoading(false);
    }
  };

  return (
    <div style={styles.container}>
      <div style={styles.panel}>
        <h2 style={styles.title}>moltBattle Viewer</h2>

        {/* Connection Status */}
        <div style={styles.statusContainer}>
          <div
            style={{
              ...styles.statusDot,
              backgroundColor: connected ? '#48bb78' : '#f56565',
            }}
          />
          <span style={styles.statusText}>
            {connected ? 'Connected' : 'Disconnected'}
          </span>
        </div>

        {/* Inline Error Display */}
        {replayError && (
          <div style={styles.errorContainer}>
            <span style={styles.errorText}>{replayError}</span>
            <div style={styles.errorButtons}>
              <button
                onClick={() => setReplayError(null)}
                style={styles.errorButton}
              >
                Dismiss
              </button>
              <button
                onClick={() => {
                  setReplayError(null);
                  document.querySelector<HTMLInputElement>('input[type="file"]')?.click();
                }}
                style={styles.retryButton}
              >
                Try Again
              </button>
            </div>
          </div>
        )}

        {/* Loading Spinner */}
        {replayLoading && (
          <div style={styles.loadingContainer}>
            <div style={styles.spinner} />
            <span style={styles.loadingText}>Loading replay...</span>
          </div>
        )}

        {/* Live Spectate Section */}
        <div style={styles.section}>
          <h3 style={styles.sectionTitle}>Live Spectate</h3>

          <label style={styles.label}>
            Server URL
            <input
              type="text"
              value={serverUrl}
              onChange={(e) => setServerUrl(e.target.value)}
              style={styles.input}
              placeholder="ws://localhost:3030/spectate"
            />
          </label>

          <label style={styles.label}>
            Match ID
            <input
              type="text"
              value={matchId}
              onChange={(e) => setMatchId(e.target.value)}
              style={styles.input}
              placeholder="Enter match ID"
            />
          </label>

          <label style={styles.label}>
            Perspective
            <select
              value={perspective}
              onChange={(e) =>
                setPerspective(e.target.value as 'full' | 'team_0' | 'team_1')
              }
              style={styles.select}
            >
              <option value="full">Full View (Spectator)</option>
              <option value="team_0">Team 0 View</option>
              <option value="team_1">Team 1 View</option>
            </select>
          </label>

          <button onClick={handleConnect} style={styles.button}>
            Connect
          </button>
        </div>

        {/* Replay Section */}
        <div style={styles.section}>
          <h3 style={styles.sectionTitle}>Replay</h3>

          <label style={styles.label}>
            Load Replay File
            <input
              type="file"
              accept=".json"
              onChange={handleFileSelect}
              style={styles.fileInput}
            />
          </label>
        </div>
      </div>
    </div>
  );
}

const styles: Record<string, React.CSSProperties> = {
  container: {
    position: 'fixed',
    top: 20,
    left: 20,
    zIndex: 1000,
  },
  panel: {
    width: '320px',
    backgroundColor: 'rgba(0, 0, 0, 0.9)',
    color: 'white',
    borderRadius: '8px',
    padding: '20px',
    boxShadow: '0 4px 6px rgba(0, 0, 0, 0.3)',
  },
  title: {
    margin: '0 0 16px 0',
    fontSize: '20px',
    fontWeight: 'bold',
    color: '#e2e8f0',
  },
  statusContainer: {
    display: 'flex',
    alignItems: 'center',
    gap: '8px',
    marginBottom: '16px',
    padding: '8px',
    backgroundColor: 'rgba(255, 255, 255, 0.05)',
    borderRadius: '4px',
  },
  statusDot: {
    width: '10px',
    height: '10px',
    borderRadius: '50%',
  },
  statusText: {
    fontSize: '14px',
    color: '#cbd5e0',
  },
  errorContainer: {
    marginBottom: '16px',
    padding: '10px',
    backgroundColor: 'rgba(245, 101, 101, 0.15)',
    border: '1px solid #f56565',
    borderRadius: '4px',
  },
  errorText: {
    display: 'block',
    fontSize: '13px',
    color: '#fc8181',
    marginBottom: '8px',
    lineHeight: '1.4',
  },
  errorButtons: {
    display: 'flex',
    gap: '8px',
  },
  errorButton: {
    padding: '4px 12px',
    backgroundColor: '#4a5568',
    color: 'white',
    border: 'none',
    borderRadius: '4px',
    fontSize: '12px',
    cursor: 'pointer',
  },
  retryButton: {
    padding: '4px 12px',
    backgroundColor: '#e53e3e',
    color: 'white',
    border: 'none',
    borderRadius: '4px',
    fontSize: '12px',
    cursor: 'pointer',
  },
  loadingContainer: {
    display: 'flex',
    alignItems: 'center',
    gap: '10px',
    marginBottom: '16px',
    padding: '10px',
    backgroundColor: 'rgba(66, 153, 225, 0.15)',
    border: '1px solid #4299e1',
    borderRadius: '4px',
  },
  spinner: {
    width: '16px',
    height: '16px',
    border: '2px solid rgba(255, 255, 255, 0.3)',
    borderTopColor: '#4299e1',
    borderRadius: '50%',
    animation: 'spin 0.8s linear infinite',
  },
  loadingText: {
    fontSize: '13px',
    color: '#90cdf4',
  },
  section: {
    marginBottom: '20px',
    paddingBottom: '20px',
    borderBottom: '1px solid rgba(255, 255, 255, 0.1)',
  },
  sectionTitle: {
    margin: '0 0 12px 0',
    fontSize: '16px',
    fontWeight: 'bold',
    color: '#cbd5e0',
  },
  label: {
    display: 'block',
    marginBottom: '12px',
    fontSize: '14px',
    color: '#a0aec0',
  },
  input: {
    display: 'block',
    width: '100%',
    marginTop: '4px',
    padding: '8px',
    backgroundColor: '#2d3748',
    color: 'white',
    border: '1px solid #4a5568',
    borderRadius: '4px',
    fontSize: '14px',
    boxSizing: 'border-box',
  },
  select: {
    display: 'block',
    width: '100%',
    marginTop: '4px',
    padding: '8px',
    backgroundColor: '#2d3748',
    color: 'white',
    border: '1px solid #4a5568',
    borderRadius: '4px',
    fontSize: '14px',
    boxSizing: 'border-box',
  },
  fileInput: {
    display: 'block',
    marginTop: '4px',
    fontSize: '14px',
    color: '#cbd5e0',
    width: '100%',
  },
  button: {
    width: '100%',
    padding: '10px',
    backgroundColor: '#4299e1',
    color: 'white',
    border: 'none',
    borderRadius: '4px',
    fontSize: '14px',
    fontWeight: 'bold',
    cursor: 'pointer',
    marginTop: '8px',
  },
};
