// TypeScript types mirroring Rust src/server/protocol.rs
// UnitId is serialized as { team: number, index: number } from Rust

export interface UnitId {
  team: number;
  index: number;
}

// Messages sent from server to agent/spectator
// Discriminated union matching Rust's #[serde(tag = "type", rename_all = "snake_case")]
export type ServerMessage =
  | RegisteredMessage
  | QueuedMessage
  | MatchStartMessage
  | ObserveMessage
  | ActionAckMessage
  | ErrorMessage
  | MatchEndMessage;

export interface RegisteredMessage {
  type: 'registered';
  agent_id: string;
}

export interface QueuedMessage {
  type: 'queued';
  position: number;
}

export interface MatchStartMessage {
  type: 'match_start';
  match_id: string;
  team: number;
  map_width: number;
  map_height: number;
  units: UnitInfo[];
  elevation?: number[];
}

export interface ObserveMessage {
  type: 'observe';
  tick: number;
  units: UnitSnapshot[];
  resource_nodes: ResourceNodeSnapshot[];
  energy: number;
  events: EventSnapshot[];
  minerals: number;
  gas: number;
  supply_used: number;
  supply_cap: number;
  buildings: BuildingSnapshot[];
  building_counts: [number, number];
  upgrades: string[];
  production_queues: ProductionQueueSnapshot[];
  visibility_grid?: number[]; // flat 96x96 array, 0=hidden 1=visible (Phase 38 readiness)
}

export interface ActionAckMessage {
  type: 'action_ack';
  tick: number;
}

export interface ErrorMessage {
  type: 'error';
  code: string;
  message: string;
  tick: number | null;
}

export interface MatchEndMessage {
  type: 'match_end';
  winner: number | null;
  reason: string;
  building_counts: [number, number];
  unit_counts: [number, number];
}

// Initial unit data sent at match start
export interface UnitInfo {
  unit_id: UnitId;
  unit_type: string;
  team: number;
  x: number;
  y: number;
}

// Per-tick visible unit state (only fog-visible units included)
export interface UnitSnapshot {
  unit_id: UnitId;
  unit_type: string; // v2.0: "Worker" | "Marine" | "Marauder" | "Firebat" | "Tank" | "Disruptor" | "Scout" | "Sniper" | "Medic"
  x: number;
  y: number;
  hp: number;
  max_hp: number;
  alive: boolean;
  vx: number;       // velocity x (tiles/tick) - 0 when stationary. serde(default) on Rust side.
  vy: number;       // velocity y (tiles/tick) - 0 when stationary. serde(default) on Rust side.
  activity: string; // "idle" | "moving" | "attacking" | "gathering" etc. serde(default) on Rust side.
  activity_target: unknown; // target position/entity for current activity. serde(default) on Rust side.
}

// Resource node state
export interface ResourceNodeSnapshot {
  id: number;
  x: number;
  y: number;
  active: boolean;
  respawn_ticks_remaining: number;
  channeling_team: number | null;
}

// Building state (fog-filtered)
export interface BuildingSnapshot {
  building_id: number;
  building_type: string;
  x: number;
  y: number;
  hp: number;
  max_hp: number;
  team: number;
  is_constructing: boolean;
  construction_progress: number;
}

// Production queue state (own buildings only)
export interface ProductionQueueSnapshot {
  building_id: number;
  queue: string[];
  current_progress: number;
}

// Simplified event for agents (LOD1 filtered)
export interface EventSnapshot {
  tick: number;
  event_type: string;
  data: unknown;
}

// Messages the spectator client sends to server (for future Plan 02)
export type SpectatorClientMessage = {
  type: 'spectate';
  match_id: string;
  perspective: 'full' | 'team_0' | 'team_1';
};

// The server sends standard ServerMessage (Observe, MatchStart, MatchEnd) to spectators
