// Module-level death direction cache
// Written by gameStore when detecting deaths, read+deleted by Units.tsx when starting death animation
// Separate from vfxStore to avoid interfering with CombatVFX's event drain

export const deathDirectionCache = new Map<string, number>(); // unit key ("team_index") -> topple angle (radians)
