import { useRef, useEffect } from 'react'
import * as THREE from 'three'

export default function Terrain() {
  const meshRef = useRef<THREE.Mesh>(null)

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

    // PlaneGeometry with 95 segments = 96 vertices per axis
    // Vertex at (vx, vy) corresponds to map position (vx, vy)
    // position array has (96*96) vertices * 3 components (x,y,z)

    for (let vy = 0; vy < 96; vy++) {
      for (let vx = 0; vx < 96; vx++) {
        const vertexIndex = vy * 96 + vx
        const positionIndex = vertexIndex * 3

        // Set Y coordinate based on elevation (0.5 units per elevation level)
        const elev = elevation[vy * 96 + vx]
        position.setY(positionIndex, elev * 0.5)
      }
    }

    position.needsUpdate = true

    // Vertex colors: low ground, high ground, obstacles
    const colors = new Float32Array(96 * 96 * 3)

    // Color palette
    const lowGroundColor = new THREE.Color('#2d3748')
    const highGroundColor = new THREE.Color('#4a5568')
    const obstacleColor = new THREE.Color('#1a1a2e')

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

    // Enable vertex colors
    const material = meshRef.current.material as THREE.MeshStandardMaterial
    material.vertexColors = true
    material.needsUpdate = true

  }, [])

  return (
    <mesh
      ref={meshRef}
      position={[48, 0, 48]}
      rotation={[-Math.PI / 2, 0, 0]}
      receiveShadow
    >
      <planeGeometry args={[96, 96, 95, 95]} />
      <meshStandardMaterial />
    </mesh>
  )
}
