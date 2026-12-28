import * as THREE from "three";
import type { Point } from "@/lib/map/levels";
import type { Painted } from "@/stores/moments-pages";
import { CLEAR } from "./geometry";
import type { Stage } from "./stage";

/** Half a square's width, in m. */
const HALF = 0.25;

/** How far paint is lifted off the ground, in m, so it doesn't sink into
 * it. */
const LIFT = 0.06;

/** How many corners the brush's ring has. */
const ROUND = 48;

const COLOR = "#ff4fa3";

/** Each corner's place in a square, by x and z, in its heights' order. */
const CORNERS = [
  [-HALF, -HALF],
  [HALF, -HALF],
  [-HALF, HALF],
  [HALF, HALF],
] as const;

/** Its two triangles' corners. */
const FACES = [0, 2, 1, 1, 2, 3];

/** The corners of `painted`'s triangles. */
function trianglesOf(painted: Painted) {
  const at = new Float32Array(painted.size * FACES.length * 3);
  let i = 0;
  for (const square of painted.values())
    for (const k of FACES) {
      const [dx, dz] = CORNERS[k] ?? [0, 0];
      at[i++] = (square[0] ?? 0) + dx;
      at[i++] = (square[3 + k] ?? 0) + LIFT;
      at[i++] = (square[2] ?? 0) + dz;
    }
  return at;
}

/** Paint on `stage`'s ground, and the ring that shows the brush. */
export function openPaintMesh(stage: Stage) {
  const over = new THREE.Group();
  const fill = new THREE.MeshBasicMaterial({
    color: COLOR,
    opacity: 0.55,
    transparent: true,
    depthWrite: false,
    side: THREE.DoubleSide,
    polygonOffset: true,
    polygonOffsetFactor: -6,
    polygonOffsetUnits: -6,
    clippingPlanes: [stage.cut],
  });
  const paint = new THREE.Mesh(new THREE.BufferGeometry(), fill);
  const line = new THREE.LineBasicMaterial({ color: COLOR, depthTest: false });
  const circle = Array.from({ length: ROUND }, (_, i) => {
    const turn = (i / ROUND) * Math.PI * 2;
    return new THREE.Vector3(Math.cos(turn), 0, Math.sin(turn));
  });
  const ring = new THREE.LineLoop(
    new THREE.BufferGeometry().setFromPoints(circle),
    line,
  );
  ring.visible = false;
  for (const drawn of [paint, ring]) {
    drawn.layers.set(CLEAR);
    drawn.frustumCulled = false;
    // Over every tint.
    drawn.renderOrder = 1e6;
  }
  over.add(paint, ring);
  stage.scene.add(over);

  return {
    /** Draws `painted` in place of the last. */
    show(painted: Painted) {
      paint.geometry.dispose();
      paint.geometry = new THREE.BufferGeometry();
      paint.geometry.setAttribute(
        "position",
        new THREE.BufferAttribute(trianglesOf(painted), 3),
      );
      stage.repaint();
    },
    /** Puts the brush's ring at `at`, or takes it off. */
    aim(at: Point | null, size: number) {
      ring.visible = at !== null;
      if (at) ring.position.set(at[0], at[1] + LIFT * 2, at[2]);
      ring.scale.setScalar(size);
      stage.repaint();
    },
    close() {
      stage.scene.remove(over);
      paint.geometry.dispose();
      ring.geometry.dispose();
      fill.dispose();
      line.dispose();
      stage.repaint();
    },
  };
}

export type PaintMesh = ReturnType<typeof openPaintMesh>;
