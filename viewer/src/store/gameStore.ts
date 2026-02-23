import { create } from 'zustand';
import {
  ObserveMessage,
  UnitSnapshot,
  ResourceNodeSnapshot,
  BuildingSnapshot,
  ProductionQueueSnapshot,
  MatchStartMessage,
  MatchEndMessage,
} from '../types/protocol';
import { useVFXStore, CombatVFXEvent } from './vfxStore';
import { useEventFeedStore } from './eventFeedStore';
import { deathDirectionCache } from '../systems/deathDirectionCache';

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
  resourceNodes: Record<number, ResourceNodeSnapshot>; // keyed by id
  buildingCounts: [number, number];
  energy: number;

  // v2.0 RTS data
  minerals: number;
  gas: number;
  supplyUsed: number;
  supplyCap: number;
  buildings: Record<number, BuildingSnapshot>; // keyed by building_id
  upgrades: string[];
  productionQueues: Record<number, ProductionQueueSnapshot>; // keyed by building_id

  // Fog of war
  visibilityGrid: number[]; // flat 96x96 from server, empty = all visible

  // Match result
  matchEnded: boolean;
  winner: number | null;
  winReason: string | null;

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
  resourceNodes: {},
  buildingCounts: [0, 0] as [number, number],
  energy: 0,
  minerals: 0,
  gas: 0,
  supplyUsed: 0,
  supplyCap: 0,
  buildings: {},
  upgrades: [],
  productionQueues: {},
  visibilityGrid: [],
  matchEnded: false,
  winner: null,
  winReason: null,
};

export const useGameStore = create<GameState>((set, get) => ({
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
    });
  },

  updateFromObservation: (obs: ObserveMessage) => {
    // Index units by "team_index" for O(1) lookups
    const units: Record<string, UnitSnapshot> = {};
    for (const unit of obs.units) {
      const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
      units[key] = unit;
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

    // --- VFX event detection (before state update) ---
    const vfxEvents: CombatVFXEvent[] = [];
    const prevUnits = get().units;

    // Detect unit deaths via alive-state diff
    for (const unit of obs.units) {
      const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
      const prev = prevUnits[key];
      if (prev && prev.alive && !unit.alive) {
        vfxEvents.push({
          type: 'unit_died',
          tick: obs.tick,
          position: [unit.x, 0.25, unit.y],
          team: unit.unit_id.team,
          entityType: unit.unit_type,
        });

        // Compute topple direction (away from killer) for death animation
        let toppleAngle: number | null = null;

        // Search observation events for a unit_died event matching this unit
        if (obs.events && obs.events.length > 0) {
          for (const evt of obs.events) {
            if (evt.event_type === 'unit_died') {
              // Data is externally-tagged serde: { "UnitDied": { unit_id, killer_id } }
              const evtData = evt.data as Record<string, unknown>;
              const died = evtData?.['UnitDied'] as { unit_id?: { team: number; index: number }; killer_id?: { team: number; index: number } | null } | undefined;
              if (
                died &&
                died.unit_id?.team === unit.unit_id.team &&
                died.unit_id?.index === unit.unit_id.index &&
                died.killer_id
              ) {
                // Look up killer's position from current observation units
                const killerKey = `${died.killer_id.team}_${died.killer_id.index}`;
                const killer = units[killerKey];
                if (killer) {
                  const dx = unit.x - killer.x;
                  const dy = unit.y - killer.y;
                  if (dx !== 0 || dy !== 0) {
                    toppleAngle = Math.atan2(dx, dy);
                  }
                }
                break;
              }
            }
          }
        }

        // Fallback: topple opposite to unit's last velocity
        if (toppleAngle === null) {
          const vx = prev.vx ?? 0;
          const vy = prev.vy ?? 0;
          if (vx !== 0 || vy !== 0) {
            toppleAngle = Math.atan2(-vx, -vy);
          }
        }

        // Final fallback: deterministic angle from unit id
        if (toppleAngle === null) {
          const hash = ((unit.unit_id.team * 100 + unit.unit_id.index) * 2654435761) & 0xFFFFFFFF;
          toppleAngle = (hash / 0xFFFFFFFF) * Math.PI * 2;
        }

        deathDirectionCache.set(key, toppleAngle);
      }
    }

    // Process events from observation
    if (obs.events && obs.events.length > 0) {
      for (const evt of obs.events) {
        if (evt.event_type === 'building_destroyed') {
          const data = evt.data as { position?: [number, number]; team?: number; building_type?: string };
          if (data.position) {
            vfxEvents.push({
              type: 'building_destroyed',
              tick: obs.tick,
              position: [data.position[0], 0.5, data.position[1]],
              team: data.team ?? 0,
              entityType: data.building_type ?? 'Unknown',
            });
          }
        } else if (evt.event_type === 'unit_under_attack') {
          const data = evt.data as { unit_id?: { team: number; index: number }; attacker_id?: { team: number; index: number }; pos?: [number, number] };
          if (data.pos) {
            vfxEvents.push({
              type: 'unit_under_attack',
              tick: obs.tick,
              position: [data.pos[0], 0.25, data.pos[1]],
              team: data.unit_id?.team ?? 0,
              entityType: 'unit',
              data: { attacker_id: data.attacker_id },
            });
          }
        } else if (evt.event_type === 'building_under_attack') {
          const data = evt.data as { building_id?: number; attacker_id?: { team: number; index: number }; pos?: [number, number] };
          if (data.pos) {
            vfxEvents.push({
              type: 'building_under_attack',
              tick: obs.tick,
              position: [data.pos[0], 0.5, data.pos[1]],
              team: 0,
              entityType: 'building',
              data: { attacker_id: data.attacker_id, building_id: data.building_id },
            });
          }
        }
      }
    }

    // Push VFX events to the dedicated store
    if (vfxEvents.length > 0) {
      useVFXStore.getState().pushEvents(vfxEvents);
    }

    // Push combat events to the event feed store (kill feed)
    for (const evt of vfxEvents) {
      if (evt.type === 'unit_died') {
        useEventFeedStore.getState().pushEntry({
          tick: obs.tick,
          type: 'unit_died',
          team: evt.team,
          entityType: evt.entityType,
          text: `${evt.entityType} destroyed`,
        });
      } else if (evt.type === 'building_destroyed') {
        useEventFeedStore.getState().pushEntry({
          tick: obs.tick,
          type: 'building_destroyed',
          team: evt.team,
          entityType: evt.entityType,
          text: `${evt.entityType} razed`,
        });
      }
    }

    // Batch all updates in a single state change
    set({
      tick: obs.tick,
      units,
      resourceNodes,
      buildingCounts: obs.building_counts || [0, 0],
      energy: obs.energy,
      minerals: obs.minerals,
      gas: obs.gas,
      supplyUsed: obs.supply_used,
      supplyCap: obs.supply_cap,
      buildings,
      upgrades: obs.upgrades,
      productionQueues,
      visibilityGrid: obs.visibility_grid || [],
    });
  },

  handleMatchEnd: (msg: MatchEndMessage) => {
    set({
      matchEnded: true,
      winner: msg.winner,
      winReason: msg.reason,
    });
  },

  reset: () => {
    useEventFeedStore.getState().clear();
    set(initialState);
  },
}));
