import { useGameStore } from '../store/gameStore';
import { useViewerStore } from '../store/viewerStore';
import { interpolationBuffer } from './Interpolator';
import {
  UnitSnapshot,
  ControlPointSnapshot,
  ResourceNodeSnapshot,
  BuildingSnapshot,
  ObserveMessage,
} from '../types/protocol';

// Replay JSON format from moltbots replay-export
interface ReplayMetadata {
  seed: number;
  map_width: number;
  map_height: number;
  duration_ticks: number;
  winner: number | null;
  final_vp: [number, number];
  team_names: [string, string];
}

interface ReplaySnapshot {
  tick: number;
  units: UnitSnapshot[];
  control_points: ControlPointSnapshot[];
  resource_nodes: ResourceNodeSnapshot[];
  vp: [number, number];
  buildings?: BuildingSnapshot[];
}

interface ReplayData {
  metadata: ReplayMetadata;
  snapshots: ReplaySnapshot[];
}

class ReplayPlayer {
  private data: ReplayData | null = null;
  private currentSnapshotIndex = 0;
  private accumulator = 0; // fractional tick accumulator
  private lastFrameTime = 0;
  private animationFrameId: number | null = null;

  async loadFromFile(file: File): Promise<void> {
    const text = await file.text();
    this.data = JSON.parse(text) as ReplayData;
    this.currentSnapshotIndex = 0;
    this.accumulator = 0;

    // Set viewer store metadata
    const viewerStore = useViewerStore.getState();
    viewerStore.setReplayMaxTick(this.data.metadata.duration_ticks);
    viewerStore.setReplayTick(0);
    viewerStore.setMode('replay');

    // Set game store metadata
    const gameStore = useGameStore.getState();
    gameStore.handleMatchStart({
      type: 'match_start',
      match_id: 'replay',
      team: 255, // spectator
      map_width: this.data.metadata.map_width,
      map_height: this.data.metadata.map_height,
      units: [],
    });

    // Feed first snapshot
    this.feedSnapshot(0);

    console.info(
      `[ReplayPlayer] Loaded replay: ${this.data.snapshots.length} snapshots, ${this.data.metadata.duration_ticks} ticks`
    );
  }

  async loadFromUrl(url: string): Promise<void> {
    const response = await fetch(url);
    const data = (await response.json()) as ReplayData;

    this.data = data;
    this.currentSnapshotIndex = 0;
    this.accumulator = 0;

    // Set viewer store metadata
    const viewerStore = useViewerStore.getState();
    viewerStore.setReplayMaxTick(this.data.metadata.duration_ticks);
    viewerStore.setReplayTick(0);
    viewerStore.setMode('replay');

    // Set game store metadata
    const gameStore = useGameStore.getState();
    gameStore.handleMatchStart({
      type: 'match_start',
      match_id: 'replay',
      team: 255, // spectator
      map_width: this.data.metadata.map_width,
      map_height: this.data.metadata.map_height,
      units: [],
    });

    // Feed first snapshot
    this.feedSnapshot(0);

    console.info(
      `[ReplayPlayer] Loaded replay from URL: ${this.data.snapshots.length} snapshots, ${this.data.metadata.duration_ticks} ticks`
    );
  }

  start(): void {
    if (this.animationFrameId !== null) {
      // Already running
      return;
    }

    this.lastFrameTime = performance.now();
    this.tick();
    console.info('[ReplayPlayer] Playback started');
  }

  stop(): void {
    if (this.animationFrameId !== null) {
      cancelAnimationFrame(this.animationFrameId);
      this.animationFrameId = null;
      console.info('[ReplayPlayer] Playback stopped');
    }
  }

  private tick = (): void => {
    const now = performance.now();
    const delta = now - this.lastFrameTime;
    this.lastFrameTime = now;

    const viewerStore = useViewerStore.getState();

    if (!viewerStore.isPaused && this.data) {
      // Advance time based on playback speed
      // Snapshots are periodic (every 100 ticks typically)
      // Base tick rate: 10Hz = 100ms per tick
      // We advance through snapshots, not individual ticks
      const snapshotsPerSecond = viewerStore.playbackSpeed * 10; // 10Hz = 10 snapshots/sec at 1x if snapshots are 100 ticks apart
      const snapshotsPerMs = snapshotsPerSecond / 1000;
      this.accumulator += delta * snapshotsPerMs;

      while (
        this.accumulator >= 1 &&
        this.currentSnapshotIndex < this.data.snapshots.length - 1
      ) {
        this.currentSnapshotIndex++;
        this.accumulator -= 1;
        this.feedSnapshot(this.currentSnapshotIndex);
      }
    }

    this.animationFrameId = requestAnimationFrame(this.tick);
  };

  seekToTick(targetTick: number): void {
    if (!this.data) return;

    // Find the snapshot closest to targetTick (at or before)
    let idx = 0;
    for (let i = 0; i < this.data.snapshots.length; i++) {
      if (this.data.snapshots[i].tick <= targetTick) {
        idx = i;
      } else {
        break;
      }
    }

    this.currentSnapshotIndex = idx;
    this.accumulator = 0;
    this.feedSnapshot(idx);
    console.info(`[ReplayPlayer] Seeked to tick ${this.data.snapshots[idx].tick} (snapshot ${idx})`);
  }

  private feedSnapshot(index: number): void {
    if (!this.data || index >= this.data.snapshots.length || index < 0) return;

    const snapshot = this.data.snapshots[index];
    const gameStore = useGameStore.getState();

    // Convert replay snapshot to ObserveMessage format
    // v2.0 fields have defaults for backwards compatibility with v1.0 replays
    const observeMsg: ObserveMessage = {
      type: 'observe',
      tick: snapshot.tick,
      units: snapshot.units,
      control_points: snapshot.control_points,
      resource_nodes: snapshot.resource_nodes || [],
      vp: snapshot.vp,
      energy: 0, // Replays don't track energy (spectator perspective)
      events: [],
      minerals: 0, // v2.0: replays don't track resources (spectator perspective)
      gas: 0,
      supply_used: 0,
      supply_cap: 0,
      buildings: snapshot.buildings || [], // v2.0: optional for backwards compatibility
      upgrades: [],
      production_queues: [],
    };

    gameStore.updateFromObservation(observeMsg);
    interpolationBuffer.addSnapshot(observeMsg);

    useViewerStore.getState().setReplayTick(snapshot.tick);
  }

  get isLoaded(): boolean {
    return this.data !== null;
  }

  get metadata(): ReplayMetadata | null {
    return this.data?.metadata || null;
  }
}

// Singleton export
export const replayPlayer = new ReplayPlayer();
