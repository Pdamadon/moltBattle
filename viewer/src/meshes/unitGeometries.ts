import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';

// Vertex color constants for merged geometry parts.
// When multiplied with instanceColor (team color) in the shader:
//   WHITE (1,1,1) = full team color passthrough
//   DARK (0.35,0.35,0.35) = darkened team color for accent parts (barrels, treads, weapons)
const WHITE = new THREE.Color(1, 1, 1);
const DARK = new THREE.Color(0.35, 0.35, 0.35);

/**
 * Adds a uniform vertex color attribute to every vertex of a geometry.
 * REQUIRED on ALL geometries before merging — if any geometry is missing
 * vertex colors, mergeGeometries will return null.
 */
function addVertexColors(geo: THREE.BufferGeometry, color: THREE.Color): THREE.BufferGeometry {
  const count = geo.attributes.position.count;
  const colors = new Float32Array(count * 3);
  for (let i = 0; i < count; i++) {
    colors[i * 3] = color.r;
    colors[i * 3 + 1] = color.g;
    colors[i * 3 + 2] = color.b;
  }
  geo.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  return geo;
}

// ---------------------------------------------------------------------------
// 1. Worker — Small utilitarian shape. Total height ~0.45
// ---------------------------------------------------------------------------
function createWorkerGeometry(): THREE.BufferGeometry {
  // Body: small box
  const body = new THREE.BoxGeometry(0.35, 0.3, 0.35);
  body.translate(0, 0.15, 0);
  addVertexColors(body, WHITE);

  // Head: tiny sphere
  const head = new THREE.SphereGeometry(0.1, 8, 6);
  head.translate(0, 0.35, 0);
  addVertexColors(head, WHITE);

  // Tool arm: thin cylinder angled forward-right
  const toolArm = new THREE.CylinderGeometry(0.03, 0.03, 0.25, 6);
  toolArm.rotateX(Math.PI / 4); // angle forward
  toolArm.rotateZ(-Math.PI / 6); // angle right
  toolArm.translate(0.15, 0.2, 0.1);
  addVertexColors(toolArm, DARK);

  return mergeGeometries([body, head, toolArm])!;
}

// ---------------------------------------------------------------------------
// 2. Marine — Upright infantry with weapon. Total height ~0.75
// ---------------------------------------------------------------------------
function createMarineGeometry(): THREE.BufferGeometry {
  // Body: upright box
  const body = new THREE.BoxGeometry(0.4, 0.5, 0.35);
  body.translate(0, 0.25, 0);
  addVertexColors(body, WHITE);

  // Head: sphere on top
  const head = new THREE.SphereGeometry(0.15, 8, 6);
  head.translate(0, 0.6, 0);
  addVertexColors(head, WHITE);

  // Weapon: thin cylinder held at right side, pointing forward
  const weapon = new THREE.CylinderGeometry(0.04, 0.04, 0.4, 6);
  weapon.rotateX(Math.PI / 2);
  weapon.translate(0.2, 0.35, 0.2);
  addVertexColors(weapon, DARK);

  return mergeGeometries([body, head, weapon])!;
}

// ---------------------------------------------------------------------------
// 3. Marauder — Bulky armored. Total height ~0.72
// ---------------------------------------------------------------------------
function createMarauderGeometry(): THREE.BufferGeometry {
  // Body: wide box
  const body = new THREE.BoxGeometry(0.6, 0.55, 0.55);
  body.translate(0, 0.275, 0);
  addVertexColors(body, WHITE);

  // Left shoulder pad
  const leftShoulder = new THREE.BoxGeometry(0.15, 0.1, 0.25);
  leftShoulder.translate(-0.3, 0.6, 0);
  addVertexColors(leftShoulder, WHITE);

  // Right shoulder pad
  const rightShoulder = new THREE.BoxGeometry(0.15, 0.1, 0.25);
  rightShoulder.translate(0.3, 0.6, 0);
  addVertexColors(rightShoulder, WHITE);

  // Head: small sphere
  const head = new THREE.SphereGeometry(0.12, 8, 6);
  head.translate(0, 0.6, 0);
  addVertexColors(head, WHITE);

  return mergeGeometries([body, leftShoulder, rightShoulder, head])!;
}

// ---------------------------------------------------------------------------
// 4. Tank — Vehicle with turret. Total height ~0.55
// ---------------------------------------------------------------------------
function createTankGeometry(): THREE.BufferGeometry {
  // Body: wide low box
  const body = new THREE.BoxGeometry(0.7, 0.35, 0.9);
  body.translate(0, 0.175, 0);
  addVertexColors(body, WHITE);

  // Turret: cylinder on top
  const turret = new THREE.CylinderGeometry(0.25, 0.25, 0.2, 8);
  turret.translate(0, 0.45, 0);
  addVertexColors(turret, WHITE);

  // Barrel: thin cylinder extending forward from turret
  const barrel = new THREE.CylinderGeometry(0.06, 0.06, 0.5, 6);
  barrel.rotateX(Math.PI / 2);
  barrel.translate(0, 0.45, 0.4);
  addVertexColors(barrel, DARK);

  // Left tread
  const leftTread = new THREE.BoxGeometry(0.12, 0.2, 0.95);
  leftTread.translate(-0.4, 0.1, 0);
  addVertexColors(leftTread, DARK);

  // Right tread
  const rightTread = new THREE.BoxGeometry(0.12, 0.2, 0.95);
  rightTread.translate(0.4, 0.1, 0);
  addVertexColors(rightTread, DARK);

  return mergeGeometries([body, turret, barrel, leftTread, rightTread])!;
}

// ---------------------------------------------------------------------------
// 5. Firebat — Wide, flame weapon. Total height ~0.67
// ---------------------------------------------------------------------------
function createFirebatGeometry(): THREE.BufferGeometry {
  // Body: wide box
  const body = new THREE.BoxGeometry(0.55, 0.5, 0.45);
  body.translate(0, 0.25, 0);
  addVertexColors(body, WHITE);

  // Head: small sphere
  const head = new THREE.SphereGeometry(0.12, 8, 6);
  head.translate(0, 0.55, 0);
  addVertexColors(head, WHITE);

  // Left flame nozzle: short thick cylinder, angled forward
  const leftNozzle = new THREE.CylinderGeometry(0.06, 0.06, 0.25, 6);
  leftNozzle.rotateX(Math.PI / 3); // angle forward
  leftNozzle.translate(-0.25, 0.35, 0.2);
  addVertexColors(leftNozzle, DARK);

  // Right flame nozzle: short thick cylinder, angled forward
  const rightNozzle = new THREE.CylinderGeometry(0.06, 0.06, 0.25, 6);
  rightNozzle.rotateX(Math.PI / 3); // angle forward
  rightNozzle.translate(0.25, 0.35, 0.2);
  addVertexColors(rightNozzle, DARK);

  return mergeGeometries([body, head, leftNozzle, rightNozzle])!;
}

// ---------------------------------------------------------------------------
// 6. Scout — Sleek, small, rounded. Total height ~0.5
// ---------------------------------------------------------------------------
function createScoutGeometry(): THREE.BufferGeometry {
  // Body: sphere
  const body = new THREE.SphereGeometry(0.25, 12, 8);
  body.translate(0, 0.25, 0);
  addVertexColors(body, WHITE);

  // Fin: thin vertical box on top
  const fin = new THREE.BoxGeometry(0.04, 0.2, 0.3);
  fin.translate(0, 0.45, 0);
  addVertexColors(fin, DARK);

  return mergeGeometries([body, fin])!;
}

// ---------------------------------------------------------------------------
// 7. Disruptor — Angular energy/tech. Total height ~0.7
// ---------------------------------------------------------------------------
function createDisruptorGeometry(): THREE.BufferGeometry {
  // Body: octahedron
  const body = new THREE.OctahedronGeometry(0.35);
  body.translate(0, 0.35, 0);
  addVertexColors(body, WHITE);

  // Left energy prong: thin cylinder angled outward from top
  const leftProng = new THREE.CylinderGeometry(0.03, 0.03, 0.3, 6);
  leftProng.rotateZ(Math.PI / 4); // angle outward-left
  leftProng.translate(-0.2, 0.6, 0);
  addVertexColors(leftProng, DARK);

  // Right energy prong: thin cylinder angled outward from top
  const rightProng = new THREE.CylinderGeometry(0.03, 0.03, 0.3, 6);
  rightProng.rotateZ(-Math.PI / 4); // angle outward-right
  rightProng.translate(0.2, 0.6, 0);
  addVertexColors(rightProng, DARK);

  return mergeGeometries([body, leftProng, rightProng])!;
}

// ---------------------------------------------------------------------------
// 8. Sniper — Tall, thin with long rifle. Total height ~0.8
// ---------------------------------------------------------------------------
function createSniperGeometry(): THREE.BufferGeometry {
  // Body: narrow tall box
  const body = new THREE.BoxGeometry(0.3, 0.6, 0.25);
  body.translate(0, 0.3, 0);
  addVertexColors(body, WHITE);

  // Head: small sphere
  const head = new THREE.SphereGeometry(0.1, 8, 6);
  head.translate(0, 0.7, 0);
  addVertexColors(head, WHITE);

  // Long rifle: thin cylinder pointing forward
  const rifle = new THREE.CylinderGeometry(0.03, 0.03, 0.6, 6);
  rifle.rotateX(Math.PI / 2);
  rifle.translate(0.15, 0.45, 0.3);
  addVertexColors(rifle, DARK);

  return mergeGeometries([body, head, rifle])!;
}

// ---------------------------------------------------------------------------
// Exports
// ---------------------------------------------------------------------------

/** Merged BufferGeometry for each of the 8 unit types, with vertex colors. */
export const UNIT_GEOMETRIES: Record<string, THREE.BufferGeometry> = {
  worker: createWorkerGeometry(),
  marine: createMarineGeometry(),
  marauder: createMarauderGeometry(),
  tank: createTankGeometry(),
  firebat: createFirebatGeometry(),
  scout: createScoutGeometry(),
  disruptor: createDisruptorGeometry(),
  sniper: createSniperGeometry(),
};

/** Heights for health bar positioning (total mesh height + small gap above). */
export const UNIT_HEIGHTS: Record<string, number> = {
  worker: 0.65,
  marine: 0.95,
  marauder: 0.92,
  tank: 0.75,
  firebat: 0.87,
  scout: 0.7,
  disruptor: 0.9,
  sniper: 1.0,
};
