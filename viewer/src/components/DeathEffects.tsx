import { VFXParticles, RenderMode } from 'wawa-vfx';
import { AdditiveBlending } from 'three';

/**
 * Declarative VFXParticles definition for unit death bursts.
 * Emit calls are handled by CombatVFX.tsx (single drain point).
 */
export default function DeathEffects() {
  return (
    <VFXParticles
      name="deathBurst"
      settings={{
        nbParticles: 200,
        gravity: [0, -3, 0],
        fadeAlpha: [1, 0],
        fadeSize: [1, 0.5],
        intensity: 2.5, // Above Bloom luminanceThreshold=1 for glow
        renderMode: RenderMode.Billboard,
        blendingMode: AdditiveBlending,
      }}
    />
  );
}
