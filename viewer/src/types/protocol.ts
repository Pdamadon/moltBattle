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
}

export interface ObserveMessage {
  type: 'observe';
  tick: number;
  units: UnitSnapshot[];
  control_points: ControlPointSnapshot[];
  resource_nodes: ResourceNodeSnapshot[];
  vp: [number, number];
  energy: number;
  events: EventSnapshot[];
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
  winner: number;
  reason: string;
  final_vp: [number, number];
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
  unit_type: string; // "tank" | "skirmisher" | "disruptor" | "scout"
  x: number;
  y: number;
  hp: number;
  max_hp: number;
  alive: boolean;
}

// Control point state
export interface ControlPointSnapshot {
  id: number;
  x: number;
  y: number;
  owner: number | null;
  capture_progress: [number, number];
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
