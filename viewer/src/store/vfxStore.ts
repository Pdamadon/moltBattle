import { create } from 'zustand';

export interface CombatVFXEvent {
  type: 'unit_died' | 'building_destroyed' | 'unit_under_attack' | 'building_under_attack';
  tick: number;
  position: [number, number, number]; // world-space [x, y_height, z]
  team: number;
  entityType: string; // unit_type or building_type
  data?: Record<string, unknown>; // optional extra fields (killer_id, attacker position, etc.)
}

interface VFXStoreState {
  pendingEvents: CombatVFXEvent[];
  pushEvents: (events: CombatVFXEvent[]) => void;
  drainEvents: () => CombatVFXEvent[];
}

export const useVFXStore = create<VFXStoreState>((set, get) => ({
  pendingEvents: [],
  pushEvents: (events) =>
    set((s) => ({ pendingEvents: [...s.pendingEvents, ...events] })),
  drainEvents: () => {
    const events = get().pendingEvents;
    if (events.length > 0) set({ pendingEvents: [] });
    return events;
  },
}));
