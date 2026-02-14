import { useGameStore } from '../store/gameStore';
import { ServerMessage, SpectatorClientMessage } from '../types/protocol';
import { interpolationBuffer } from './Interpolator';

class SpectatorClient {
  private ws: WebSocket | null = null;
  private reconnectAttempts = 0;
  private maxReconnectAttempts = 10;
  private reconnectTimeout: ReturnType<typeof setTimeout> | null = null;
  private url = '';
  private matchId = '';
  private perspective: 'full' | 'team_0' | 'team_1' = 'full';

  connect(url: string, matchId: string, perspective: 'full' | 'team_0' | 'team_1'): void {
    // Store params for reconnection
    this.url = url;
    this.matchId = matchId;
    this.perspective = perspective;

    // Clear any pending reconnect
    if (this.reconnectTimeout) {
      clearTimeout(this.reconnectTimeout);
      this.reconnectTimeout = null;
    }

    console.info(`[SpectatorClient] Connecting to ${url}...`);

    try {
      // Create WebSocket connection
      this.ws = new WebSocket(url);

      this.ws.onopen = () => {
        console.info('[SpectatorClient] WebSocket connected');

        // Send spectate message with match ID and perspective
        const spectateMsg: SpectatorClientMessage = {
          type: 'spectate',
          match_id: this.matchId,
          perspective: this.perspective,
        };

        this.ws?.send(JSON.stringify(spectateMsg));

        // Update connection state in store
        useGameStore.getState().setConnected(true);

        // Reset reconnect counter on successful connection
        this.reconnectAttempts = 0;
      };

      this.ws.onmessage = (event) => {
        try {
          const msg: ServerMessage = JSON.parse(event.data);

          // Dispatch to appropriate store handler based on message type
          switch (msg.type) {
            case 'match_start':
              console.info(`[SpectatorClient] Match started: ${msg.match_id}`);
              useGameStore.getState().handleMatchStart(msg);
              break;

            case 'observe':
              // Update game state from observation
              useGameStore.getState().updateFromObservation(msg);
              // Feed observation into interpolation buffer
              interpolationBuffer.addSnapshot(msg);
              break;

            case 'match_end':
              console.info(`[SpectatorClient] Match ended: winner=${msg.winner}, reason=${msg.reason}`);
              useGameStore.getState().handleMatchEnd(msg);
              break;

            case 'error':
              console.error(`[SpectatorClient] Server error: ${msg.message} (code: ${msg.code})`);
              break;

            default:
              // Ignore other message types (registered, queued, action_ack)
              break;
          }
        } catch (err) {
          console.error('[SpectatorClient] Failed to parse message:', err);
        }
      };

      this.ws.onclose = () => {
        console.info('[SpectatorClient] WebSocket closed');
        useGameStore.getState().setConnected(false);

        // Attempt reconnection if not at max attempts
        if (this.reconnectAttempts < this.maxReconnectAttempts) {
          this.reconnect();
        } else {
          console.error('[SpectatorClient] Max reconnect attempts reached');
        }
      };

      this.ws.onerror = (error) => {
        console.error('[SpectatorClient] WebSocket error:', error);
      };
    } catch (err) {
      console.error('[SpectatorClient] Failed to create WebSocket:', err);
      useGameStore.getState().setConnected(false);

      // Attempt reconnection
      if (this.reconnectAttempts < this.maxReconnectAttempts) {
        this.reconnect();
      }
    }
  }

  disconnect(): void {
    console.info('[SpectatorClient] Disconnecting...');

    // Clear reconnect timeout
    if (this.reconnectTimeout) {
      clearTimeout(this.reconnectTimeout);
      this.reconnectTimeout = null;
    }

    // Close WebSocket
    if (this.ws) {
      this.ws.close();
      this.ws = null;
    }

    // Update store
    useGameStore.getState().setConnected(false);

    // Reset reconnect counter
    this.reconnectAttempts = 0;
  }

  private reconnect(): void {
    // Exponential backoff: delay = min(1000 * 2^attempts, 30000)
    const delay = Math.min(1000 * Math.pow(2, this.reconnectAttempts), 30000);
    this.reconnectAttempts++;

    console.info(`[SpectatorClient] Reconnecting in ${delay}ms (attempt ${this.reconnectAttempts}/${this.maxReconnectAttempts})...`);

    this.reconnectTimeout = setTimeout(() => {
      this.connect(this.url, this.matchId, this.perspective);
    }, delay);
  }

  changePerspective(perspective: 'full' | 'team_0' | 'team_1'): void {
    console.info(`[SpectatorClient] Changing perspective to ${perspective}`);
    // Simple approach: disconnect and reconnect with new perspective
    // (Server filters per-connection)
    this.disconnect();
    this.connect(this.url, this.matchId, perspective);
  }
}

// Singleton export
export const spectatorClient = new SpectatorClient();
