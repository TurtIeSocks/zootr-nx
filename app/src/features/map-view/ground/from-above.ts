import * as THREE from "three";
import type { Box } from "@/lib/map/levels";
import type { Meshes } from "./geometry";
import type { Materials } from "./materials";

/** Pixels to a m, and the most either way. */
const FINE = 6;
const MOST = 2048;

/** What's read from a picture is numbers, each its own. */
const NUMBERS = {
  type: THREE.FloatType,
  minFilter: THREE.NearestFilter,
  magFilter: THREE.NearestFilter,
  generateMipmaps: false,
} as const;

/** A picture of numbers. */
export const numbers = (w: number, h: number) =>
  new THREE.WebGLRenderTarget(w, h, NUMBERS);

/** Keeps the heights of a map's ground and water as seen from above, which
 * its shader reads: what's under other ground, and how deep. */
export function fromAbove(renderer: THREE.WebGLRenderer, m: Materials) {
  const top = numbers(1, 1);
  const wet = numbers(1, 1);
  const under = numbers(1, 1);
  const eye = new THREE.OrthographicCamera();
  eye.layers.enableAll();
  eye.up.set(0, 0, -1);

  const draw = (
    into: THREE.WebGLRenderTarget,
    material: THREE.Material,
    ...all: THREE.Mesh[]
  ) => {
    const scene = new THREE.Scene();
    for (const mesh of all) {
      // A stand-in, so the mesh stays in the scene it's drawn from.
      const shape = new THREE.Mesh(
        mesh.geometry,
        Array.isArray(mesh.material) ? [material] : material,
      );
      shape.frustumCulled = false;
      scene.add(shape);
    }
    renderer.setRenderTarget(into);
    renderer.setClearColor(0, 0);
    renderer.clear();
    renderer.render(scene, eye);
    renderer.setRenderTarget(null);
  };

  return {
    /** Looks at `made` over `frame` again. */
    look(made: Meshes, [x, z, w, d]: Box, [low, high]: [number, number]) {
      const fine = Math.min(FINE, MOST / w, MOST / d);
      const size = [Math.ceil(w * fine), Math.ceil(d * fine)] as const;
      top.setSize(...size);
      wet.setSize(...size);
      under.setSize(...size);
      eye.position.set(x + w / 2, high + 1, z + d / 2);
      eye.lookAt(x + w / 2, low, z + d / 2);
      [eye.left, eye.right, eye.top, eye.bottom] = [
        -w / 2,
        w / 2,
        d / 2,
        -d / 2,
      ];
      [eye.near, eye.far] = [0, high - low + 2];
      eye.updateProjectionMatrix();
      const { uniforms } = m;
      uniforms.top.value = uniforms.wet.value = uniforms.under.value = null;
      draw(top, m.high, made.ground, made.trees);
      draw(wet, m.wet, made.water);
      uniforms.wet.value = wet.texture;
      draw(under, m.under, made.water);
      uniforms.top.value = top.texture;
      uniforms.under.value = under.texture;
    },
    dispose() {
      top.dispose();
      wet.dispose();
      under.dispose();
    },
  };
}
