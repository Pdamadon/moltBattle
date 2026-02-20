import { useFrame } from '@react-three/fiber';
import { vfxStore } from 'wawa-vfx';
import { useVFXStore } from '../store/vfxStore';
import DeathEffects from './DeathEffects';
import DestructionEffects from './DestructionEffects';

const TEAM_COLORS: Record<number, string> = {
  0: '#3b82f6', // Blue
  1: '#ef4444', // Red
};

/**
 * Top-level VFX container: mounts particle system definitions and
 * runs a single useFrame that drains combat events from vfxStore
 * and emits particles to the appropriate particle systems.
 */
export default function CombatVFX() {
  useFrame(() => {
    const events = useVFXStore.getState().drainEvents();
    if (events.length === 0) return;

    const emitter = vfxStore.getState();

    for (const evt of events) {
      if (evt.type === 'unit_died') {
        const teamColor = TEAM_COLORS[evt.team] ?? '#ffffff';

        // Emit 8 particles for death burst at unit position
        emitter.emit('deathBurst', 8, () => ({
          position: evt.position,
          direction: [
            (Math.random() - 0.5) * 2,
            Math.random() * 2 + 0.5,
            (Math.random() - 0.5) * 2,
          ] as [number, number, number],
          speed: [1 + Math.random() * 2],
          lifetime: [0.3, 0.7] as [number, number],
          scale: [0.08 + Math.random() * 0.12, 0.08 + Math.random() * 0.12, 1] as [number, number, number],
          rotation: [0, 0, Math.random() * Math.PI * 2] as [number, number, number],
          rotationSpeed: [0, 0, (Math.random() - 0.5) * 4] as [number, number, number],
          colorStart: teamColor,
          colorEnd: '#333333',
        }));
      } else if (evt.type === 'building_destroyed') {
        // Emit 15 particles for destruction debris at building position
        emitter.emit('destructionDebris', 15, () => ({
          position: evt.position,
          direction: [
            (Math.random() - 0.5) * 3,
            Math.random() * 3 + 1,
            (Math.random() - 0.5) * 3,
          ] as [number, number, number],
          speed: [1.5 + Math.random() * 2.5],
          lifetime: [0.4, 1.0] as [number, number],
          scale: [0.15 + Math.random() * 0.25, 0.15 + Math.random() * 0.25, 1] as [number, number, number],
          rotation: [0, 0, Math.random() * Math.PI * 2] as [number, number, number],
          rotationSpeed: [
            (Math.random() - 0.5) * 3,
            (Math.random() - 0.5) * 3,
            (Math.random() - 0.5) * 3,
          ] as [number, number, number],
          colorStart: '#f59e0b',
          colorEnd: '#3d2b1a',
        }));
      }
    }
  });

  return (
    <group>
      <DeathEffects />
      <DestructionEffects />
    </group>
  );
}
