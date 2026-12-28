import * as THREE from "three";
import type { GroundPiece, GroundShown, MapGround } from "@/bindings";
import type { SkinData } from "./load";
import type { Materials } from "./materials";
import { type Body, runs, runsThere, shownWaters } from "./mesh";

/** Which of the picture's eyes see a mesh: only the first picks, and the
 * trees only hide marks. */
export const SEEN = 0;
export const CLEAR = 1;
export const TREES = 2;

/** The meshes of a ground. */
export interface Meshes {
  ground: THREE.Mesh;
  trees: THREE.Mesh;
  unseen: THREE.Mesh;
  water: THREE.Mesh;
}

/** A ground's meshes, with nothing there until {@link change} says what is.
 * All but the water share their points. */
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
    trees: solid(m.ground),
    unseen: solid(m.unseen),
    water: new THREE.Mesh(new THREE.BufferGeometry(), m.water),
  };
  made.trees.layers.set(TREES);
  made.unseen.layers.set(CLEAR);
  made.water.layers.set(CLEAR);
  for (const mesh of Object.values(made)) {
    mesh.frustumCulled = false;
    mesh.matrixAutoUpdate = false;
  }
  return made;
}

/** Where each of a dungeon's floors is: none for what's no dungeon. */
export function plans(head: MapGround, body: Body) {
  if (!head.plans) return null;
  const made = new THREE.DataTexture(
    body.plans,
    ...head.plans.size,
    THREE.RedFormat,
  );
  made.unpackAlignment = 1;
  made.minFilter = made.magFilter = THREE.LinearFilter;
  made.needsUpdate = true;
  return made;
}

/** Which pieces each mesh of a ground's is. */
const KINDS = {
  ground: (p: GroundPiece) => !p.unseen && !p.trees,
  trees: (p: GroundPiece) => !p.unseen && p.trees,
  unseen: (p: GroundPiece) => p.unseen,
};

/** Leaves only what's `there` of `made`, the meshes of `head` and `body`. */
export function change(
  made: Meshes,
  head: MapGround,
  body: Body,
  there: GroundShown,
) {
  for (const kind of ["ground", "trees", "unseen"] as const) {
    const { geometry } = made[kind];
    geometry.clearGroups();
    for (const run of runs(head.pieces, there.pieces, KINDS[kind]))
      geometry.addGroup(run.start, run.count, 0);
  }
  const { points, deep } = shownWaters(head, body.waters, there.waters);
  const wet = new THREE.BufferGeometry();
  wet.setAttribute("position", new THREE.BufferAttribute(points, 3));
  wet.setAttribute("deep", new THREE.BufferAttribute(deep, 1));
  made.water.geometry.dispose();
  made.water.geometry = wet;
}

/** A ground whose pieces look as they do in the game. */
export interface Dressed {
  data: SkinData;
  /** Its pieces' looks. */
  skins: THREE.Mesh;
  /** What of it has none. */
  bare: THREE.Mesh;
  pictures: THREE.DataArrayTexture;
}

/** `made`'s ground in the looks of `data`, with nothing there until
 * {@link dress} says what is. */
export function dressed(made: Meshes, data: SkinData, m: Materials): Dressed {
  const { head, body } = data;
  const own = made.ground.geometry;
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(body.points, 3));
  g.setAttribute("uv", new THREE.BufferAttribute(body.uvs, 2));
  g.setAttribute("paint", new THREE.BufferAttribute(body.paints, 1));
  g.setIndex(new THREE.BufferAttribute(body.corners, 1));
  const rest = new THREE.BufferGeometry();
  rest.setAttribute("position", own.getAttribute("position"));
  rest.setIndex(own.getIndex());
  const { side } = head;
  const pictures = new THREE.DataArrayTexture(
    body.pictures,
    side,
    side,
    head.pictures,
  );
  pictures.colorSpace = THREE.SRGBColorSpace;
  pictures.wrapS = pictures.wrapT = THREE.RepeatWrapping;
  pictures.magFilter = THREE.LinearFilter;
  pictures.minFilter = THREE.LinearMipmapLinearFilter;
  pictures.generateMipmaps = true;
  pictures.anisotropy = 4;
  pictures.needsUpdate = true;
  const skins = new THREE.Mesh(g, [m.skin]);
  const bare = new THREE.Mesh(rest, [m.ground]);
  for (const mesh of [skins, bare]) {
    mesh.layers.set(CLEAR);
    mesh.frustumCulled = false;
    mesh.matrixAutoUpdate = false;
  }
  return { data, skins, bare, pictures };
}

/** Leaves only what's `there` of `to`. */
export function dress(to: Dressed, there: GroundShown) {
  const { head } = to.data;
  for (const [mesh, parts] of [
    [to.skins, head.skins],
    [to.bare, head.bare],
  ] as const) {
    mesh.geometry.clearGroups();
    for (const { start, count } of runsThere(parts, there.pieces))
      mesh.geometry.addGroup(start, count, 0);
  }
}

/** Lets go of `it`. */
export function undress(it: Dressed) {
  it.skins.geometry.dispose();
  it.bare.geometry.dispose();
  it.pictures.dispose();
}

/** Lets go of `made`. */
export function dropMeshes(made: Meshes | null) {
  for (const mesh of Object.values(made ?? {})) mesh.geometry.dispose();
}
