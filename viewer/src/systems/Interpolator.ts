import { ObserveMessage } from '../types/protocol';

interface Snapshot {
  timestamp: number; // performance.now() when received
  tick: number;
  units: Map<string, { x: number; y: number; hp: number; alive: boolean; vx: number; vy: number }>;
}

class InterpolationBuffer {
  private snapshots: Snapshot[] = [];
  private renderDelay = 150; // ms - render 150ms behind latest snapshot

  // Called when new Observe arrives from WebSocket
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

  // Called every frame (60fps) from useFrame
  // Returns interpolated positions and velocity for all entities
  // Velocity is passed through from the 'to' snapshot (discrete, not interpolated)
  getInterpolatedPositions(): Map<string, { x: number; y: number; vx: number; vy: number }> {
    const result = new Map<string, { x: number; y: number; vx: number; vy: number }>();

    if (this.snapshots.length < 2) {
      // Not enough data to interpolate, return latest positions
      if (this.snapshots.length === 1) {
        for (const [key, data] of this.snapshots[0].units) {
          result.set(key, { x: data.x, y: data.y, vx: data.vx, vy: data.vy });
        }
      }
      return result;
    }

    const renderTime = performance.now() - this.renderDelay;

    // Find two snapshots to interpolate between
    let from: Snapshot | null = null;
    let to: Snapshot | null = null;

    for (let i = 1; i < this.snapshots.length; i++) {
      if (this.snapshots[i].timestamp >= renderTime) {
        from = this.snapshots[i - 1];
        to = this.snapshots[i];
        break;
      }
    }

    // If renderTime is past all snapshots, use last two
    if (!from || !to) {
      from = this.snapshots[this.snapshots.length - 2];
      to = this.snapshots[this.snapshots.length - 1];
    }

    // Calculate interpolation alpha (0.0 to 1.0)
    const duration = to.timestamp - from.timestamp;
    const elapsed = renderTime - from.timestamp;
    const alpha = duration > 0 ? Math.max(0, Math.min(1, elapsed / duration)) : 1;

    // Interpolate all units present in the 'to' snapshot
    for (const [key, toData] of to.units) {
      const fromData = from.units.get(key);
      if (fromData) {
        // Linear interpolation for position; velocity is discrete (from 'to' snapshot)
        result.set(key, {
          x: fromData.x + (toData.x - fromData.x) * alpha,
          y: fromData.y + (toData.y - fromData.y) * alpha,
          vx: toData.vx,
          vy: toData.vy,
        });
      } else {
        // Unit appeared (newly visible) - use target position directly
        result.set(key, { x: toData.x, y: toData.y, vx: toData.vx, vy: toData.vy });
      }
    }

    return result;
  }

  clear(): void {
    this.snapshots = [];
  }
}

// Singleton export
export const interpolationBuffer = new InterpolationBuffer();
