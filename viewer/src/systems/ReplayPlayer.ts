import { useGameStore } from '../store/gameStore';
import { useViewerStore } from '../store/viewerStore';
import { interpolationBuffer } from './Interpolator';
import {
  UnitSnapshot,
  ResourceNodeSnapshot,
  BuildingSnapshot,
  ObserveMessage,
} from '../types/protocol';

// Replay JSON format from moltbots replay-export (v2 enriched)
interface ReplayMetadata {
  seed: number;
  map_width: number;
  map_height: number;
  duration_ticks: number;
  winner: number | null;
  win_reason?: string;
  team_names: [string, string];
  timestamp: number;
}

interface ReplayTeamResources {
  minerals: number;
  gas: number;
  supply_used: number;
  supply_cap: number;
}

interface ReplayTeamUpgrades {
  weapon_level: number;
  armor_level: number;
  abilities: string[];
}

interface ReplayBuilding {
  building_id: number;
  building_type: string;
  team: number;
  x: number;
  y: number;
  hp: number;
  max_hp: number;
  is_constructing: boolean;
  construction_progress: number;
}

interface ReplaySnapshot {
  tick: number;
  units: UnitSnapshot[];
  resource_nodes: ResourceNodeSnapshot[];
  buildings: ReplayBuilding[];
  team_resources: [ReplayTeamResources, ReplayTeamResources];
  team_upgrades: [ReplayTeamUpgrades, ReplayTeamUpgrades];
  events: unknown[];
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
  private _isLoading = false;
  private previousPositions: Map<string, { x: number; y: number }> = new Map();
  private previousTick = 0;

  get isLoading(): boolean {
    return this._isLoading;
  }

  /**
   * Pre-compute velocity (vx/vy) and defaults (activity, activity_target) for ALL
   * snapshots at load time. This ensures both "from" and "to" snapshots have
   * velocity data for smooth tick-based replay interpolation.
   */
  private precomputeVelocities(): void {
    if (!this.data) return;

    let prevPositions = new Map<string, { x: number; y: number }>();
    let prevTick = 0;

    for (const snapshot of this.data.snapshots) {
      const tickDelta = prevTick > 0 ? (snapshot.tick - prevTick) / 10 : 0;

      for (const unit of snapshot.units) {
        const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
        const prev = prevPositions.get(key);

        // eslint-disable-next-line @typescript-eslint/no-explicit-any
        const mutable = unit as any;
        if (prev && tickDelta > 0) {
          mutable.vx = (unit.x - prev.x) / tickDelta;
          mutable.vy = (unit.y - prev.y) / tickDelta;
        } else {
          mutable.vx = mutable.vx ?? 0;
          mutable.vy = mutable.vy ?? 0;
        }

        if (unit.activity === undefined) {
          mutable.activity = '';
        }
        if (unit.activity_target === undefined) {
          mutable.activity_target = null;
        }
      }

      prevPositions = new Map();
      for (const unit of snapshot.units) {
        const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
        prevPositions.set(key, { x: unit.x, y: unit.y });
      }
      prevTick = snapshot.tick;
    }

    // Velocities now baked into snapshot data — feedSnapshot will skip re-computation
  }

  async loadFromFile(file: File): Promise<void> {
    this._isLoading = true;
    try {
      const text = await file.text();
      this.data = JSON.parse(text) as ReplayData;
      this.currentSnapshotIndex = 0;
      this.accumulator = 0;
      this.previousPositions.clear();
      this.previousTick = 0;

      // Pre-compute velocities for all snapshots (enables smooth replay interpolation)
      this.precomputeVelocities();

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
    } finally {
      this._isLoading = false;
    }
  }

  async loadFromUrl(url: string): Promise<void> {
    this._isLoading = true;
    try {
      const response = await fetch(url);
      if (!response.ok) {
        throw new Error(`HTTP ${response.status}: ${response.statusText}`);
      }
      const data = (await response.json()) as ReplayData;

      this.data = data;
      this.currentSnapshotIndex = 0;
      this.accumulator = 0;
      this.previousPositions.clear();
      this.previousTick = 0;

      // Pre-compute velocities for all snapshots (enables smooth replay interpolation)
      this.precomputeVelocities();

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
    } finally {
      this._isLoading = false;
    }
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

    if (this.data) {
      if (!viewerStore.isPaused) {
        // Advance time based on playback speed
        // Snapshots are periodic (every 100 ticks typically)
        // At 10Hz tick rate, 100 ticks = 10 seconds of game time
        // So at 1x speed: 1 snapshot per 10 seconds = 0.1 snapshots/sec
        const ticksPerSnapshot = this.data.snapshots.length > 1
          ? this.data.snapshots[1].tick - this.data.snapshots[0].tick
          : 100;
        const gameSecondsPerSnapshot = ticksPerSnapshot / 10; // 10Hz tick rate
        const snapshotsPerSecond = viewerStore.playbackSpeed / gameSecondsPerSnapshot;
        const snapshotsPerMs = snapshotsPerSecond / 1000;

        // Debug: log speed on first tick
        if (this.currentSnapshotIndex === 0 && this.accumulator === 0) {
          console.info(
            `[ReplayPlayer] Speed calc: ticksPerSnap=${ticksPerSnapshot}, gameSecPerSnap=${gameSecondsPerSnapshot}, speed=${viewerStore.playbackSpeed}x, snaps/sec=${snapshotsPerSecond.toFixed(4)}`
          );
        }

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

      // Update smooth tick-based interpolation every frame (even when paused)
      const currentIdx = this.currentSnapshotIndex;
      const nextIdx = Math.min(currentIdx + 1, this.data.snapshots.length - 1);
      const alpha = currentIdx === nextIdx ? 1 : this.accumulator;
      interpolationBuffer.setReplayFrame(
        this.data.snapshots[currentIdx].units,
        this.data.snapshots[nextIdx].units,
        alpha,
      );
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
    this.previousPositions.clear();
    this.previousTick = 0;
    this.feedSnapshot(idx);
    console.info(`[ReplayPlayer] Seeked to tick ${this.data.snapshots[idx].tick} (snapshot ${idx})`);
  }

  private feedSnapshot(index: number): void {
    if (!this.data || index >= this.data.snapshots.length || index < 0) return;

    const snapshot = this.data.snapshots[index];
    const gameStore = useGameStore.getState();

    // Compute velocity from position deltas for replay mode
    // Only compute when vx/vy are missing/zero (future replays may include them)
    const currentTick = snapshot.tick;
    const tickDelta = this.previousTick > 0 ? (currentTick - this.previousTick) / 10 : 0; // convert ticks to seconds at 10Hz

    for (const unit of snapshot.units) {
      // Skip if replay already provides non-zero velocity
      if (unit.vx !== undefined && unit.vx !== 0) continue;
      if (unit.vy !== undefined && unit.vy !== 0) continue;

      const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
      const prev = this.previousPositions.get(key);

      // eslint-disable-next-line @typescript-eslint/no-explicit-any -- mutating deserialized JSON in-place
      const mutable = unit as any;
      if (prev && tickDelta > 0) {
        mutable.vx = (unit.x - prev.x) / tickDelta;
        mutable.vy = (unit.y - prev.y) / tickDelta;
      } else {
        mutable.vx = 0;
        mutable.vy = 0;
      }

      // Ensure activity/activity_target defaults for replay units
      if (unit.activity === undefined) {
        mutable.activity = '';
      }
      if (unit.activity_target === undefined) {
        mutable.activity_target = null;
      }
    }

    // Update previous positions for next snapshot
    this.previousPositions.clear();
    for (const unit of snapshot.units) {
      const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
      this.previousPositions.set(key, { x: unit.x, y: unit.y });
    }
    this.previousTick = currentTick;

    // Map team resources (default to 0 for missing fields)
    // Note: ObserveMessage only has one set of resource fields (spectator sees team 0 by default)
    // Both teams' resources are available via team_resources array for future per-team overlays
    const res0 = snapshot.team_resources?.[0] || { minerals: 0, gas: 0, supply_used: 0, supply_cap: 0 };
    const _res1 = snapshot.team_resources?.[1] || { minerals: 0, gas: 0, supply_used: 0, supply_cap: 0 };
    void _res1; // available for future per-team resource overlay

    // Map upgrades to string arrays
    const upg0 = snapshot.team_upgrades?.[0];
    const upg1 = snapshot.team_upgrades?.[1];
    const upgradeNames: string[] = [];
    if (upg0) {
      for (let i = 0; i < upg0.weapon_level; i++) upgradeNames.push(`WeaponLv${i + 1}`);
      for (let i = 0; i < upg0.armor_level; i++) upgradeNames.push(`ArmorLv${i + 1}`);
      upgradeNames.push(...upg0.abilities);
    }
    if (upg1) {
      for (let i = 0; i < upg1.weapon_level; i++) upgradeNames.push(`T2_WeaponLv${i + 1}`);
      for (let i = 0; i < upg1.armor_level; i++) upgradeNames.push(`T2_ArmorLv${i + 1}`);
      upgradeNames.push(...upg1.abilities.map(a => `T2_${a}`));
    }

    // Map buildings to BuildingSnapshot format
    const buildings: BuildingSnapshot[] = (snapshot.buildings || []).map(b => ({
      building_id: b.building_id,
      building_type: b.building_type,
      x: b.x,
      y: b.y,
      hp: b.hp,
      max_hp: b.max_hp,
      team: b.team,
      is_constructing: b.is_constructing,
      construction_progress: b.construction_progress,
    }));

    // Derive building_counts from buildings array (count non-constructing buildings per team)
    const buildingsArray = snapshot.buildings || [];
    const buildingCounts: [number, number] = [0, 0];
    for (const b of buildingsArray) {
      if (!b.is_constructing && (b.team === 0 || b.team === 1)) {
        buildingCounts[b.team]++;
      }
    }

    const observeMsg: ObserveMessage = {
      type: 'observe',
      tick: snapshot.tick,
      units: snapshot.units,
      resource_nodes: snapshot.resource_nodes || [],
      energy: 0,
      events: (snapshot.events || []).map((raw) => {
        const evt = raw as { tick?: number; event_type?: string; data?: unknown };
        return {
          tick: evt.tick ?? snapshot.tick,
          event_type: evt.event_type ?? '',
          data: evt.data ?? {},
        };
      }),
      minerals: res0.minerals,
      gas: res0.gas,
      supply_used: res0.supply_used,
      supply_cap: res0.supply_cap,
      buildings,
      building_counts: buildingCounts,
      upgrades: upgradeNames,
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
