import { create } from 'zustand';
import {
  ObserveMessage,
  UnitSnapshot,
  ControlPointSnapshot,
  ResourceNodeSnapshot,
  BuildingSnapshot,
  ProductionQueueSnapshot,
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
  terrainElevation: number[];

  // Current tick data (latest received)
  tick: number;
  units: Record<string, UnitSnapshot>; // keyed by "team_index" (e.g., "0_2")
  controlPoints: Record<number, ControlPointSnapshot>; // keyed by id
  resourceNodes: Record<number, ResourceNodeSnapshot>; // keyed by id
  vp: [number, number];
  energy: number;

  // v2.0 RTS data
  minerals: number;
  gas: number;
  supplyUsed: number;
  supplyCap: number;
  buildings: Record<number, BuildingSnapshot>; // keyed by building_id
  upgrades: string[];
  productionQueues: Record<number, ProductionQueueSnapshot>; // keyed by building_id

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
  mapWidth: 96,
  mapHeight: 96,
  terrainElevation: [],
  tick: 0,
  units: {},
  controlPoints: {},
  resourceNodes: {},
  vp: [0, 0] as [number, number],
  energy: 0,
  minerals: 0,
  gas: 0,
  supplyUsed: 0,
  supplyCap: 0,
  buildings: {},
  upgrades: [],
  productionQueues: {},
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
      terrainElevation: msg.elevation || [],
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

    // Index buildings by building_id
    const buildings: Record<number, BuildingSnapshot> = {};
    for (const building of obs.buildings) {
      buildings[building.building_id] = building;
    }

    // Index production queues by building_id
    const productionQueues: Record<number, ProductionQueueSnapshot> = {};
    for (const queue of obs.production_queues) {
      productionQueues[queue.building_id] = queue;
    }

    // Batch all updates in a single state change
    set({
      tick: obs.tick,
      units,
      controlPoints,
      resourceNodes,
      vp: obs.vp,
      energy: obs.energy,
      minerals: obs.minerals,
      gas: obs.gas,
      supplyUsed: obs.supply_used,
      supplyCap: obs.supply_cap,
      buildings,
      upgrades: obs.upgrades,
      productionQueues,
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
