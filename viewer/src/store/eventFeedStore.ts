import { create } from 'zustand';

export interface FeedEntry {
  id: number;
  tick: number;
  timestamp: number; // Date.now() for TTL-based pruning
  type: 'unit_died' | 'building_destroyed';
  team: number;
  entityType: string; // unit_type or building_type name
  text: string; // Pre-formatted display text like "Marine destroyed"
}

interface EventFeedState {
  entries: FeedEntry[];
  nextId: number;
  pushEntry: (entry: Omit<FeedEntry, 'id' | 'timestamp'>) => void;
  clear: () => void;
}

const MAX_ENTRIES = 20;

export const useEventFeedStore = create<EventFeedState>((set) => ({
  entries: [],
  nextId: 0,
  pushEntry: (entry) =>
    set((s) => {
      const newEntry: FeedEntry = {
        ...entry,
        id: s.nextId,
        timestamp: Date.now(),
      };
      const updated = [...s.entries, newEntry];
      // Ring buffer: drop oldest when exceeding max
      const trimmed = updated.length > MAX_ENTRIES
        ? updated.slice(updated.length - MAX_ENTRIES)
        : updated;
      return { entries: trimmed, nextId: s.nextId + 1 };
    }),
  clear: () => set({ entries: [], nextId: 0 }),
}));
