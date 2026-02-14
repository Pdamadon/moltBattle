import { create } from 'zustand';

interface ViewerState {
  // Perspective
  perspective: 'full' | 'team_0' | 'team_1';

  // Playback (for replay mode)
  mode: 'live' | 'replay';
  playbackSpeed: number; // 0.5, 1, 2, 4
  isPaused: boolean;

  // Replay state
  replayTick: number;
  replayMaxTick: number;

  // Actions
  setPerspective: (p: 'full' | 'team_0' | 'team_1') => void;
  setMode: (m: 'live' | 'replay') => void;
  setPlaybackSpeed: (s: number) => void;
  togglePause: () => void;
  setReplayTick: (t: number) => void;
  setReplayMaxTick: (t: number) => void;
}

export const useViewerStore = create<ViewerState>((set) => ({
  // Initial state
  perspective: 'full',
  mode: 'live',
  playbackSpeed: 1,
  isPaused: false,
  replayTick: 0,
  replayMaxTick: 0,

  // Actions
  setPerspective: (p) => set({ perspective: p }),
  setMode: (m) => set({ mode: m }),
  setPlaybackSpeed: (s) => set({ playbackSpeed: s }),
  togglePause: () => set((state) => ({ isPaused: !state.isPaused })),
  setReplayTick: (t) => set({ replayTick: t }),
  setReplayMaxTick: (t) => set({ replayMaxTick: t }),
}));
