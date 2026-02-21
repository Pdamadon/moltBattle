import { useRef, useEffect } from 'react';
import { useGameStore } from '../store/gameStore';
import './Minimap.css';

const MINIMAP_SIZE = 180;

export default function Minimap() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const units = useGameStore((s) => s.units);
  const buildings = useGameStore((s) => s.buildings);
  const mapWidth = useGameStore((s) => s.mapWidth);
  const mapHeight = useGameStore((s) => s.mapHeight);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const scale = MINIMAP_SIZE / Math.max(mapWidth, mapHeight);

    // Clear background
    ctx.fillStyle = '#1a1a2e';
    ctx.fillRect(0, 0, MINIMAP_SIZE, MINIMAP_SIZE);

    // Draw buildings as 4x4 squares
    for (const b of Object.values(buildings)) {
      ctx.fillStyle = b.team === 0 ? '#3b82f6' : '#ef4444';
      ctx.fillRect(b.x * scale - 2, b.y * scale - 2, 4, 4);
    }

    // Draw alive units as small circles
    for (const u of Object.values(units)) {
      if (!u.alive) continue;
      ctx.fillStyle = u.unit_id.team === 0 ? '#60a5fa' : '#f87171';
      ctx.beginPath();
      ctx.arc(u.x * scale, u.y * scale, 1.5, 0, Math.PI * 2);
      ctx.fill();
    }

    // Border
    ctx.strokeStyle = 'rgba(255,255,255,0.3)';
    ctx.lineWidth = 1;
    ctx.strokeRect(0, 0, MINIMAP_SIZE, MINIMAP_SIZE);
  }, [units, buildings, mapWidth, mapHeight]);

  return (
    <div className="minimap">
      <canvas ref={canvasRef} width={MINIMAP_SIZE} height={MINIMAP_SIZE} />
    </div>
  );
}
