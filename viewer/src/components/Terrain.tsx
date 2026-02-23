import { useRef, useEffect } from 'react'
import * as THREE from 'three'
// CSM import reserved for Phase 38 fog shader integration
// import CustomShaderMaterial from 'three-custom-shader-material'

// --- Resource positions (static, from MineralPatches.tsx / setup.rs) ---

// Resource positions -- reserved for Phase 38 CSM shader uniforms
// const MINERAL_POSITIONS: [number, number][] = [
//   [5,44],[5,46],[5,48],[5,50],[6,45],[6,49],
//   [90,44],[90,46],[90,48],[90,50],[89,45],[89,49],
//   [19,32],[19,34],[19,36],[19,38],[20,33],[20,37],
//   [76,32],[76,34],[76,36],[76,38],[75,33],[75,37],
//   [21,68],[21,70],[21,72],[21,74],[22,69],[22,73],
//   [74,68],[74,70],[74,72],[74,74],[73,69],[73,73],
// ]
//
// const GAS_POSITIONS: [number, number][] = [
//   [11,46],[84,46],[25,35],[70,35],[27,71],[68,71],
// ]

// --- GLSL shaders (module-level, never re-created) ---

// --- GLSL shaders reserved for Phase 38 CSM fog integration ---
// Commented out to avoid noUnusedLocals TS errors; will be re-enabled in Phase 38.
//
// const terrainVertexShader = /* glsl */ `
//   varying vec2 vWorldPos;
//   void main() {
//     vec4 worldPos = modelMatrix * vec4(position, 1.0);
//     vWorldPos = worldPos.xz;
//   }
// `
//
// const terrainFragmentShader = /* glsl */ `
//   varying vec2 vWorldPos;
//   uniform vec2 uMineralPositions[36];
//   uniform vec2 uGasPositions[6];
//   uniform int uMineralCount;
//   uniform int uGasCount;
//   float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
//   float noise(vec2 p) {
//     vec2 i = floor(p); vec2 f = fract(p);
//     f = f * f * (3.0 - 2.0 * f);
//     return mix(mix(hash(i), hash(i+vec2(1,0)), f.x), mix(hash(i+vec2(0,1)), hash(i+vec2(1,1)), f.x), f.y);
//   }
//   void main() {
//     float n = noise(vWorldPos * 0.5);
//     float noiseOffset = (n - 0.5) * 0.08;
//     csm_DiffuseColor.rgb += noiseOffset;
//     vec2 distFromCenter = abs(vWorldPos - vec2(48.0, 48.0));
//     float maxDist = max(distFromCenter.x, distFromCenter.y);
//     float edgeFade = 1.0 - smoothstep(44.0, 48.0, maxDist);
//     csm_DiffuseColor.a *= edgeFade;
//     float mineralInfluence = 0.0;
//     for (int i = 0; i < 36; i++) {
//       if (i >= uMineralCount) break;
//       float d = distance(vWorldPos, uMineralPositions[i]);
//       mineralInfluence = max(mineralInfluence, 1.0 - smoothstep(0.0, 2.5, d));
//     }
//     csm_DiffuseColor.rgb = mix(csm_DiffuseColor.rgb, vec3(0.231, 0.510, 0.965), mineralInfluence * 0.10);
//     float gasInfluence = 0.0;
//     for (int i = 0; i < 6; i++) {
//       if (i >= uGasCount) break;
//       float d = distance(vWorldPos, uGasPositions[i]);
//       gasInfluence = max(gasInfluence, 1.0 - smoothstep(0.0, 2.5, d));
//     }
//     csm_DiffuseColor.rgb = mix(csm_DiffuseColor.rgb, vec3(0.063, 0.725, 0.506), gasInfluence * 0.10);
//   }
// `

export default function Terrain() {
  const meshRef = useRef<THREE.Mesh>(null)

  // Uniforms for resource positions -- reserved for Phase 38 CSM shader
  // const terrainUniforms = useMemo(() => ({
  //   uMineralPositions: { value: MINERAL_POSITIONS.map(([x, y]) => new THREE.Vector2(x, y)) },
  //   uGasPositions: { value: GAS_POSITIONS.map(([x, y]) => new THREE.Vector2(x, y)) },
  //   uMineralCount: { value: MINERAL_POSITIONS.length },
  //   uGasCount: { value: GAS_POSITIONS.length },
  // }), [])

  useEffect(() => {
    if (!meshRef.current) return

    const geometry = meshRef.current.geometry as THREE.PlaneGeometry
    const position = geometry.attributes.position

    // Build elevation and walkable grids matching src/simulation/setup.rs
    const elevation = new Float32Array(96 * 96)
    const walkable = new Uint8Array(96 * 96)

    // Initialize all to low ground (0) and walkable (1)
    elevation.fill(0.0)
    walkable.fill(1)

    // Team 0 high ground: x=2..18, y=38..58 (elevation 1)
    for (let y = 38; y < 58; y++) {
      for (let x = 2; x < 18; x++) {
        elevation[y * 96 + x] = 1.0
      }
    }

    // Team 1 high ground: x=78..94, y=38..58 (elevation 1)
    for (let y = 38; y < 58; y++) {
      for (let x = 78; x < 94; x++) {
        elevation[y * 96 + x] = 1.0
      }
    }

    // Team 0 cliff walls (obstacles)
    // North side: x=2..18, y=37
    for (let x = 2; x < 18; x++) {
      walkable[37 * 96 + x] = 0
    }
    // South side: x=2..18, y=58
    for (let x = 2; x < 18; x++) {
      walkable[58 * 96 + x] = 0
    }
    // West side: x=1, y=38..58
    for (let y = 38; y < 58; y++) {
      walkable[y * 96 + 1] = 0
    }
    // East side: x=18, y=38..58 EXCEPT y=46..48 (ramp opening)
    for (let y = 38; y < 58; y++) {
      if (y < 46 || y >= 48) {
        walkable[y * 96 + 18] = 0
      }
    }

    // Team 1 cliff walls (mirrored)
    // North side: x=78..94, y=37
    for (let x = 78; x < 94; x++) {
      walkable[37 * 96 + x] = 0
    }
    // South side: x=78..94, y=58
    for (let x = 78; x < 94; x++) {
      walkable[58 * 96 + x] = 0
    }
    // East side: x=94, y=38..58
    for (let y = 38; y < 58; y++) {
      walkable[y * 96 + 94] = 0
    }
    // West side: x=77, y=38..58 EXCEPT y=46..48 (ramp opening)
    for (let y = 38; y < 58; y++) {
      if (y < 46 || y >= 48) {
        walkable[y * 96 + 77] = 0
      }
    }

    // Center rock walls
    // Left line: x=36, y=20..76 EXCEPT y=44..52 (gap)
    for (let y = 20; y < 76; y++) {
      if (y < 44 || y >= 52) {
        walkable[y * 96 + 36] = 0
      }
    }
    // Right line: x=60, y=20..76 EXCEPT y=44..52 (gap)
    for (let y = 20; y < 76; y++) {
      if (y < 44 || y >= 52) {
        walkable[y * 96 + 60] = 0
      }
    }

    // Set vertex Z positions for elevation (local Z → world Y after -PI/2 X rotation)
    // PlaneGeometry lies in XY plane; rotating -PI/2 around X maps local Z to world Y (height)
    for (let vy = 0; vy < 96; vy++) {
      for (let vx = 0; vx < 96; vx++) {
        const vertexIndex = vy * 96 + vx
        const elev = elevation[vy * 96 + vx]
        position.setZ(vertexIndex, elev * 2.0)
      }
    }

    position.needsUpdate = true

    // Vertex colors: muted neutral palette
    const colors = new Float32Array(96 * 96 * 3)

    const lowGroundColor = new THREE.Color('#4a6e2e')   // grass green
    const highGroundColor = new THREE.Color('#6b9945')   // lighter green (elevated terrain)
    const obstacleColor = new THREE.Color('#5c4a3a')     // brown (walls/cliffs)

    for (let vy = 0; vy < 96; vy++) {
      for (let vx = 0; vx < 96; vx++) {
        const vertexIndex = vy * 96 + vx
        const colorIndex = vertexIndex * 3

        let color: THREE.Color
        if (walkable[vy * 96 + vx] === 0) {
          color = obstacleColor
        } else if (elevation[vy * 96 + vx] === 1.0) {
          color = highGroundColor
        } else {
          color = lowGroundColor
        }

        colors[colorIndex] = color.r
        colors[colorIndex + 1] = color.g
        colors[colorIndex + 2] = color.b
      }
    }

    geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3))
    geometry.computeVertexNormals()
  }, [])

  return (
    <mesh
      ref={meshRef}
      position={[48, -0.1, 48]}
      rotation={[-Math.PI / 2, 0, 0]}
      receiveShadow
    >
      <planeGeometry args={[96, 96, 95, 95]} />
      <meshStandardMaterial vertexColors side={THREE.DoubleSide} />
    </mesh>
  )
}
