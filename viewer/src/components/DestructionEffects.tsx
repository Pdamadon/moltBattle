import { VFXParticles, RenderMode } from 'wawa-vfx';
import { AdditiveBlending } from 'three';

/**
 * Declarative VFXParticles definition for building destruction debris.
 * Emit calls are handled by CombatVFX.tsx (single drain point).
 */
export default function DestructionEffects() {
  return (
    <VFXParticles
      name="destructionDebris"
      settings={{
        nbParticles: 150,
        gravity: [0, -6, 0], // Heavier debris falls faster
        fadeAlpha: [1, 0],
        fadeSize: [1, 0.3],
        intensity: 2.0, // Above Bloom luminanceThreshold=1 for glow
        renderMode: RenderMode.Billboard,
        blendingMode: AdditiveBlending,
      }}
    />
  );
}
