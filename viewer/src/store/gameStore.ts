import { create } from 'zustand';
import {
  ObserveMessage,
  UnitSnapshot,
  ControlPointSnapshot,
  ResourceNodeSnapshot,
  MatchStartMessage,
  MatchEndMessage,
} from '../types/protocol';

interface GameState {
  // Connection state
  connected: boolean;
  matchId: string | null;

  // Match metadata
  mapWidth: number;
  mapHeight: number;

  // Current tick data (latest received)
  tick: number;
  units: Record<string, UnitSnapshot>; // keyed by "team_index" (e.g., "0_2")
  controlPoints: Record<number, ControlPointSnapshot>; // keyed by id
  resourceNodes: Record<number, ResourceNodeSnapshot>; // keyed by id
  vp: [number, number];
  energy: number;

  // Match result
  matchEnded: boolean;
  winner: number | null;
  winReason: string | null;
  finalVp: [number, number] | null;

  // Actions
  setConnected: (connected: boolean) => void;
  handleMatchStart: (msg: MatchStartMessage) => void;
  updateFromObservation: (obs: ObserveMessage) => void;
  handleMatchEnd: (msg: MatchEndMessage) => void;
  reset: () => void;
}

const initialState = {
  connected: false,
  matchId: null,
  mapWidth: 64,
  mapHeight: 64,
  tick: 0,
  units: {},
  controlPoints: {},
  resourceNodes: {},
  vp: [0, 0] as [number, number],
  energy: 0,
  matchEnded: false,
  winner: null,
  winReason: null,
  finalVp: null,
};

export const useGameStore = create<GameState>((set) => ({
  ...initialState,

  setConnected: (connected: boolean) => {
    set({ connected });
  },

  handleMatchStart: (msg: MatchStartMessage) => {
    set({
      matchId: msg.match_id,
      mapWidth: msg.map_width,
      mapHeight: msg.map_height,
      matchEnded: false,
      winner: null,
      winReason: null,
      finalVp: null,
    });
  },

  updateFromObservation: (obs: ObserveMessage) => {
    // Index units by "team_index" for O(1) lookups
    const units: Record<string, UnitSnapshot> = {};
    for (const unit of obs.units) {
      const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
      units[key] = unit;
    }

    // Index control points by id
    const controlPoints: Record<number, ControlPointSnapshot> = {};
    for (const cp of obs.control_points) {
      controlPoints[cp.id] = cp;
    }

    // Index resource nodes by id
    const resourceNodes: Record<number, ResourceNodeSnapshot> = {};
    for (const node of obs.resource_nodes) {
      resourceNodes[node.id] = node;
    }

    // Batch all updates in a single state change
    set({
      tick: obs.tick,
      units,
      controlPoints,
      resourceNodes,
      vp: obs.vp,
      energy: obs.energy,
    });
  },

  handleMatchEnd: (msg: MatchEndMessage) => {
    set({
      matchEnded: true,
      winner: msg.winner,
      winReason: msg.reason,
      finalVp: msg.final_vp,
    });
  },

  reset: () => {
    set(initialState);
  },
}));
