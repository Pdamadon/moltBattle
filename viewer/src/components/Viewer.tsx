import { Canvas } from '@react-three/fiber'
import { OrbitControls, Grid } from '@react-three/drei'
import Battlefield from './Battlefield'

export default function Viewer() {
  return (
    <Canvas
      camera={{
        position: [48, 70, 85],
        fov: 50,
      }}
      shadows
      flat
      style={{ width: '100vw', height: '100vh' }}
    >
      {/* Lighting */}
      <ambientLight intensity={0.6} />
      <directionalLight
        position={[60, 80, 60]}
        intensity={0.8}
        castShadow
        shadow-mapSize-width={2048}
        shadow-mapSize-height={2048}
        shadow-camera-left={-60}
        shadow-camera-right={60}
        shadow-camera-top={60}
        shadow-camera-bottom={-60}
      />

      {/* Grid overlay */}
      <Grid
        args={[96, 96]}
        cellSize={1}
        cellColor="#4a5568"
        sectionSize={8}
        sectionColor="#718096"
        position={[48, 0.02, 48]}
        rotation={[0, 0, 0]}
        infiniteGrid={false}
        fadeDistance={100}
        fadeStrength={1}
      />

      {/* Game entities */}
      <Battlefield />

      {/* Camera controls */}
      <OrbitControls
        target={[48, 0, 48]}
        minDistance={15}
        maxDistance={160}
        maxPolarAngle={Math.PI / 2.1}
        enableDamping
        dampingFactor={0.05}
      />
    </Canvas>
  )
}
