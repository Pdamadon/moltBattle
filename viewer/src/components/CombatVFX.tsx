import { useRef } from 'react';
import { useFrame } from '@react-three/fiber';
import { CameraShake, type ShakeController } from '@react-three/drei';
import { vfxStore } from 'wawa-vfx';
import { useVFXStore } from '../store/vfxStore';
import DeathEffects from './DeathEffects';
import DestructionEffects from './DestructionEffects';
import AttackLines, { type AttackLinesHandle } from './AttackLines';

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
  const shakeRef = useRef<ShakeController>(null);
  const attackLinesRef = useRef<AttackLinesHandle>(null);

  useFrame(() => {
    const events = useVFXStore.getState().drainEvents();
    if (events.length === 0) return;

    const emitter = vfxStore.getState();

    // Counters for batch effects
    let deathCount = 0;
    let buildingDestroyedCount = 0;

    for (const evt of events) {
      if (evt.type === 'unit_died') {
        deathCount++;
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
          lifetime: [0.3, 0.75] as [number, number], // max lifetime matches DEATH_DURATION in Units.tsx topple animation
          scale: [0.08 + Math.random() * 0.12, 0.08 + Math.random() * 0.12, 1] as [number, number, number],
          rotation: [0, 0, Math.random() * Math.PI * 2] as [number, number, number],
          rotationSpeed: [0, 0, (Math.random() - 0.5) * 4] as [number, number, number],
          colorStart: teamColor,
          colorEnd: '#333333',
        }));
      } else if (evt.type === 'building_destroyed') {
        buildingDestroyedCount++;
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

    // --- Attack lines: pass attack events to AttackLines via ref ---
    const attackEvents = events.filter(
      (e) => e.type === 'unit_under_attack' || e.type === 'building_under_attack',
    );
    if (attackEvents.length > 0 && attackLinesRef.current) {
      attackLinesRef.current.addAttackEvents(attackEvents);
    }

    // --- Screen shake: building destruction triggers heavy shake ---
    if (buildingDestroyedCount > 0 && shakeRef.current) {
      shakeRef.current.setIntensity(0.8);
    }

    // --- Screen shake: mass casualties (5+ deaths in one frame) trigger mild shake ---
    if (deathCount >= 5 && shakeRef.current) {
      shakeRef.current.setIntensity(0.3);
    }
  });

  return (
    <group>
      <DeathEffects />
      <DestructionEffects />
      <AttackLines ref={attackLinesRef} />
      <CameraShake
        ref={shakeRef}
        maxYaw={0.03}
        maxPitch={0.03}
        maxRoll={0.015}
        yawFrequency={10}
        pitchFrequency={10}
        rollFrequency={6}
        intensity={0}
        decay
        decayRate={0.65}
      />
    </group>
  );
}
