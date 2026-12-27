import * as THREE from "three";
import type { GroundShown, MapGround } from "@/bindings";
import type { Materials } from "./materials";
import { type Body, runs, shownWaters } from "./mesh";

/** Which of the picture's eyes see a mesh: only the first picks. */
export const SEEN = 0;
export const CLEAR = 1;

/** The meshes of a ground. */
export interface Meshes {
  ground: THREE.Mesh;
  unseen: THREE.Mesh;
  water: THREE.Mesh;
}

/** A ground's meshes, with nothing there until {@link change} says what is.
 * The seen and the unseen share their points. */
export function meshes(body: Body, m: Materials): Meshes {
  const points = new THREE.BufferAttribute(body.points, 3);
  const corners = new THREE.BufferAttribute(body.corners, 1);
  const solid = (material: THREE.Material) => {
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", points);
    g.setIndex(corners);
    return new THREE.Mesh(g, [material]);
  };
  const made = {
    ground: solid(m.ground),
    unseen: solid(m.unseen),
    water: new THREE.Mesh(new THREE.BufferGeometry(), m.water),
  };
  made.unseen.layers.set(CLEAR);
  made.water.layers.set(CLEAR);
  for (const mesh of Object.values(made)) {
    mesh.frustumCulled = false;
    mesh.matrixAutoUpdate = false;
  }
  return made;
}

/** Leaves only what's `there` of `made`, the meshes of `head` and `body`. */
export function change(
  made: Meshes,
  head: MapGround,
  body: Body,
  there: GroundShown,
) {
  for (const unseen of [false, true]) {
    const { geometry } = unseen ? made.unseen : made.ground;
    geometry.clearGroups();
    for (const { start, count } of runs(head.pieces, there.pieces, unseen))
      geometry.addGroup(start, count, 0);
  }
  const { points, deep } = shownWaters(head, body.waters, there.waters);
  const wet = new THREE.BufferGeometry();
  wet.setAttribute("position", new THREE.BufferAttribute(points, 3));
  wet.setAttribute("deep", new THREE.BufferAttribute(deep, 1));
  made.water.geometry.dispose();
  made.water.geometry = wet;
}

/** Lets go of `made`. */
export function dropMeshes(made: Meshes | null) {
  for (const mesh of Object.values(made ?? {})) mesh.geometry.dispose();
}
