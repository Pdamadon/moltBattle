import { Canvas } from '@react-three/fiber'
import { OrbitControls, Grid } from '@react-three/drei'
import Battlefield from './Battlefield'

export default function Viewer() {
  return (
    <Canvas
      camera={{
        position: [32, 50, 60],
        fov: 50,
      }}
      shadows
      flat
      style={{ width: '100vw', height: '100vh' }}
    >
      {/* Lighting */}
      <ambientLight intensity={0.6} />
      <directionalLight
        position={[40, 60, 40]}
        intensity={0.8}
        castShadow
        shadow-mapSize-width={2048}
        shadow-mapSize-height={2048}
        shadow-camera-left={-50}
        shadow-camera-right={50}
        shadow-camera-top={50}
        shadow-camera-bottom={-50}
      />

      {/* Ground plane */}
      <mesh position={[32, 0, 32]} rotation={[-Math.PI / 2, 0, 0]} receiveShadow>
        <planeGeometry args={[64, 64]} />
        <meshStandardMaterial color="#2d3748" />
      </mesh>

      {/* Grid overlay */}
      <Grid
        args={[64, 64]}
        cellSize={1}
        cellColor="#4a5568"
        sectionSize={8}
        sectionColor="#718096"
        position={[32, 0.01, 32]}
        rotation={[0, 0, 0]}
        infiniteGrid={false}
        fadeDistance={100}
        fadeStrength={1}
      />

      {/* Game entities */}
      <Battlefield />

      {/* Camera controls */}
      <OrbitControls
        target={[32, 0, 32]}
        minDistance={15}
        maxDistance={120}
        maxPolarAngle={Math.PI / 2.1}
        enableDamping
        dampingFactor={0.05}
      />
    </Canvas>
  )
}
