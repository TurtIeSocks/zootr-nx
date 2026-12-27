import * as THREE from "three";
import type { MapGround } from "@/bindings";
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

/** `head`'s shown ground. The seen and the unseen share their points. */
export function meshes(head: MapGround, body: Body, m: Materials): Meshes {
  const points = new THREE.BufferAttribute(body.points, 3);
  const corners = new THREE.BufferAttribute(body.corners, 1);
  const solid = (unseen: boolean) => {
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", points);
    g.setIndex(corners);
    for (const { start, count } of runs(head.pieces, unseen))
      g.addGroup(start, count, 0);
    return new THREE.Mesh(g, [unseen ? m.unseen : m.ground]);
  };
  const shown = shownWaters(head, body.waters);
  const wet = new THREE.BufferGeometry();
  wet.setAttribute("position", new THREE.BufferAttribute(shown.points, 3));
  wet.setAttribute("deep", new THREE.BufferAttribute(shown.deep, 1));
  const made = {
    ground: solid(false),
    unseen: solid(true),
    water: new THREE.Mesh(wet, m.water),
  };
  made.unseen.layers.set(CLEAR);
  made.water.layers.set(CLEAR);
  for (const mesh of Object.values(made)) {
    mesh.frustumCulled = false;
    mesh.matrixAutoUpdate = false;
  }
  return made;
}

/** Lets go of `made`. */
export function dropMeshes(made: Meshes | null) {
  for (const mesh of Object.values(made ?? {})) mesh.geometry.dispose();
}
