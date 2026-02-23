import { ObserveMessage, UnitSnapshot } from '../types/protocol';

interface Snapshot {
  timestamp: number; // performance.now() when received
  tick: number;
  units: Map<string, { x: number; y: number; hp: number; alive: boolean; vx: number; vy: number }>;
}

type UnitPos = { x: number; y: number; vx: number; vy: number };

class InterpolationBuffer {
  private snapshots: Snapshot[] = [];
  private renderDelay = 150; // ms - render 150ms behind latest snapshot

  // --- Replay interpolation (tick-based, bypasses time-based logic) ---
  private replayActive = false;
  private replayFrom: Map<string, UnitPos> = new Map();
  private replayTo: Map<string, UnitPos> = new Map();
  private replayAlpha = 0;

  // Called when new Observe arrives from WebSocket (live mode)
  addSnapshot(obs: ObserveMessage): void {
    const snapshot: Snapshot = {
      timestamp: performance.now(),
      tick: obs.tick,
      units: new Map(),
    };

    // Index units by "team_index" key
    for (const unit of obs.units) {
      const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
      snapshot.units.set(key, {
        x: unit.x,
        y: unit.y,
        hp: unit.hp,
        alive: unit.alive,
        vx: unit.vx ?? 0,
        vy: unit.vy ?? 0,
      });
    }

    this.snapshots.push(snapshot);

    // Keep last 5 snapshots (500ms at 10Hz)
    while (this.snapshots.length > 5) {
      this.snapshots.shift();
    }
  }

  /**
   * Set replay interpolation frame (called every animation frame by ReplayPlayer).
   * Provides smooth tick-based interpolation between two replay snapshots.
   * When active, getInterpolatedPositions() uses this instead of time-based logic.
   */
  setReplayFrame(fromUnits: UnitSnapshot[], toUnits: UnitSnapshot[], alpha: number): void {
    this.replayActive = true;
    this.replayAlpha = Math.max(0, Math.min(1, alpha));

    this.replayFrom.clear();
    for (const u of fromUnits) {
      const key = `${u.unit_id.team}_${u.unit_id.index}`;
      this.replayFrom.set(key, { x: u.x, y: u.y, vx: u.vx ?? 0, vy: u.vy ?? 0 });
    }

    this.replayTo.clear();
    for (const u of toUnits) {
      const key = `${u.unit_id.team}_${u.unit_id.index}`;
      this.replayTo.set(key, { x: u.x, y: u.y, vx: u.vx ?? 0, vy: u.vy ?? 0 });
    }
  }

  exitReplayMode(): void {
    this.replayActive = false;
    this.replayFrom.clear();
    this.replayTo.clear();
  }

  // Called every frame (60fps) from useFrame
  // Returns interpolated positions and velocity for all entities
  getInterpolatedPositions(): Map<string, UnitPos> {
    // Replay mode: tick-based interpolation (smooth between replay snapshots)
    if (this.replayActive) {
      return this.getReplayInterpolatedPositions();
    }

    // Live mode: time-based interpolation (150ms render delay)
    return this.getLiveInterpolatedPositions();
  }

  private getReplayInterpolatedPositions(): Map<string, UnitPos> {
    const result = new Map<string, UnitPos>();
    const alpha = this.replayAlpha;

    for (const [key, toData] of this.replayTo) {
      const fromData = this.replayFrom.get(key);
      if (fromData) {
        result.set(key, {
          x: fromData.x + (toData.x - fromData.x) * alpha,
          y: fromData.y + (toData.y - fromData.y) * alpha,
          vx: toData.vx,
          vy: toData.vy,
        });
      } else {
        // New unit in 'to' snapshot — use target position directly
        result.set(key, { x: toData.x, y: toData.y, vx: toData.vx, vy: toData.vy });
      }
    }

    return result;
  }

  private getLiveInterpolatedPositions(): Map<string, UnitPos> {
    const result = new Map<string, UnitPos>();

    if (this.snapshots.length < 2) {
      if (this.snapshots.length === 1) {
        for (const [key, data] of this.snapshots[0].units) {
          result.set(key, { x: data.x, y: data.y, vx: data.vx, vy: data.vy });
        }
      }
      return result;
    }

    const renderTime = performance.now() - this.renderDelay;

    let from: Snapshot | null = null;
    let to: Snapshot | null = null;

    for (let i = 1; i < this.snapshots.length; i++) {
      if (this.snapshots[i].timestamp >= renderTime) {
        from = this.snapshots[i - 1];
        to = this.snapshots[i];
        break;
      }
    }

    if (!from || !to) {
      from = this.snapshots[this.snapshots.length - 2];
      to = this.snapshots[this.snapshots.length - 1];
    }

    const duration = to.timestamp - from.timestamp;
    const elapsed = renderTime - from.timestamp;
    const alpha = duration > 0 ? Math.max(0, Math.min(1, elapsed / duration)) : 1;

    for (const [key, toData] of to.units) {
      const fromData = from.units.get(key);
      if (fromData) {
        result.set(key, {
          x: fromData.x + (toData.x - fromData.x) * alpha,
          y: fromData.y + (toData.y - fromData.y) * alpha,
          vx: toData.vx,
          vy: toData.vy,
        });
      } else {
        result.set(key, { x: toData.x, y: toData.y, vx: toData.vx, vy: toData.vy });
      }
    }

    return result;
  }

  clear(): void {
    this.snapshots = [];
    this.replayActive = false;
    this.replayFrom.clear();
    this.replayTo.clear();
  }
}

// Singleton export
export const interpolationBuffer = new InterpolationBuffer();
