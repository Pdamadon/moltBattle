import { Canvas } from '@react-three/fiber'
import { OrbitControls, SoftShadows } from '@react-three/drei'
import { EffectComposer, Bloom, SSAO, ToneMapping } from '@react-three/postprocessing'
import { ToneMappingMode, BlendFunction } from 'postprocessing'
import Battlefield from './Battlefield'

export default function Viewer() {
  return (
    <Canvas
      camera={{
        position: [48, 70, 85],
        fov: 50,
      }}
      shadows
      style={{ width: '100vw', height: '100vh' }}
    >
      {/* PCSS soft shadows */}
      <SoftShadows size={15} samples={10} focus={0} />

      {/* Three-point lighting */}
      <ambientLight intensity={0.4} color="#fdf4e3" />
      <directionalLight
        position={[50, 80, 40]}
        intensity={1.2}
        color="#fff5e6"
        castShadow
        shadow-mapSize-width={2048}
        shadow-mapSize-height={2048}
        shadow-camera-left={-55}
        shadow-camera-right={55}
        shadow-camera-top={55}
        shadow-camera-bottom={-55}
        shadow-bias={-0.0001}
        shadow-normalBias={0.02}
      />
      <directionalLight
        position={[-30, 40, -20]}
        intensity={0.3}
        color="#e0e8ff"
      />

      {/* Game entities */}
      <Battlefield />

      {/* Camera controls */}
      <OrbitControls
        makeDefault
        target={[48, 0, 48]}
        minDistance={15}
        maxDistance={160}
        maxPolarAngle={Math.PI / 2.1}
        enableDamping
        dampingFactor={0.05}
      />

      {/* Post-processing pipeline */}
      <EffectComposer>
        <Bloom intensity={0.5} luminanceThreshold={1} luminanceSmoothing={0.025} mipmapBlur />
        <SSAO blendFunction={BlendFunction.MULTIPLY} samples={16} radius={5} intensity={1.5} />
        <ToneMapping mode={ToneMappingMode.ACES_FILMIC} />
      </EffectComposer>
    </Canvas>
  )
}
