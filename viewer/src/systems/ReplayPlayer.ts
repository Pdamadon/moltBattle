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

  get isLoading(): boolean {
    return this._isLoading;
  }

  async loadFromFile(file: File): Promise<void> {
    this._isLoading = true;
    try {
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
