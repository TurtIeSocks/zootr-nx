import * as THREE from "three";
import { LineMaterial } from "three/examples/jsm/lines/LineMaterial.js";
import { LineSegments2 } from "three/examples/jsm/lines/LineSegments2.js";
import { LineSegmentsGeometry } from "three/examples/jsm/lines/LineSegmentsGeometry.js";
import type { MapShape } from "@/bindings";
import type { Look } from "@/features/map-view/view-3d";
import type { Point } from "@/lib/map/levels";
import { covers, type Draped } from "./drapes";
import { CLEAR } from "./geometry";
import type { Stage } from "./stage";

/** How far a border is lifted off the ground, in m, so it doesn't sink into
 * it. */
const LIFT = 0.05;

/** A shape on the ground. */
export interface Tint {
  /** What stands for it on the page. */
  el: SVGGElement;
  shape: MapShape;
  /** Whether it takes the pointer. */
  takes: boolean;
  look: Look | null;
  /** The pointer's on it. */
  over: boolean;
  draped: Draped | null;
}

/** Tints laid at once, drawn as one. */
interface Batch {
  tints: Set<Tint>;
  /** Where each one's corners start in the mesh. */
  starts: Map<Tint, number>;
  mesh: THREE.Mesh<THREE.BufferGeometry, THREE.Material>;
  lines: THREE.Group;
}

/** The tinted shapes on `stage`'s ground. `lay` lays them out. */
export function openTints(
  stage: Stage,
  lay: (shapes: MapShape[]) => Promise<Draped[]>,
) {
  const over = new THREE.Group();
  stage.scene.add(over);
  const fill = new THREE.MeshBasicMaterial({
    vertexColors: true,
    transparent: true,
    depthWrite: false,
    side: THREE.DoubleSide,
    polygonOffset: true,
    polygonOffsetFactor: -2,
    polygonOffsetUnits: -2,
    clippingPlanes: [stage.cut],
  });
  const strokes = new Map<string, LineMaterial>();
  const batches = new Set<Batch>();
  let queue: Tint[] = [];
  /** The tints whose look changed, and the batches whose borders did. */
  const changed = new Set<Tint>();
  const redraw = new Set<Batch>();
  let soon = false;
  let live = true;

  const batchOf = (t: Tint) => [...batches].find((b) => b.tints.has(t));

  /** Runs `settle` once what React is drawing is all in. */
  const later = () => {
    if (soon) return;
    soon = true;
    queueMicrotask(() => {
      soon = false;
      if (live) settle();
    });
  };

  const settle = () => {
    const fresh = queue;
    queue = [];
    if (fresh.length > 0)
      lay(fresh.map((t) => t.shape))
        .then((made) => live && add(fresh, made))
        // The ground's own load says what's wrong.
        .catch(() => {});
    for (const t of changed) paint(t);
    for (const b of redraw) outline(b);
    if (changed.size + redraw.size > 0) stage.repaint();
    changed.clear();
    redraw.clear();
  };

  const add = (tints: Tint[], made: Draped[]) => {
    const kept = tints.flatMap((t, i) => {
      t.draped = made[i] ?? null;
      // One dropped while it was laid out never draws.
      return t.draped && !gone.has(t) ? [t] : [];
    });
    if (kept.length === 0) return;
    const starts = new Map<Tint, number>();
    let corners = 0;
    for (const t of kept) {
      starts.set(t, corners);
      corners += (t.draped?.triangles.length ?? 0) / 3;
    }
    const at = new Float32Array(corners * 3);
    for (const [t, start] of starts)
      if (t.draped) at.set(t.draped.triangles, start * 3);
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(at, 3));
    g.setAttribute(
      "color",
      new THREE.BufferAttribute(new Float32Array(corners * 4), 4),
    );
    const mesh = new THREE.Mesh(g, fill);
    const lines = new THREE.Group();
    const b: Batch = { tints: new Set(kept), starts, mesh, lines };
    // In the order they were laid, over the water.
    mesh.renderOrder = ++last * 2;
    mesh.layers.set(CLEAR);
    mesh.frustumCulled = false;
    over.add(mesh, lines);
    batches.add(b);
    for (const t of kept) changed.add(t);
    redraw.add(b);
    later();
  };
  let last = 0;
  const gone = new WeakSet<Tint>();

  /** Colours `t`'s floor as it looks now. */
  const paint = (t: Tint) => {
    const b = batchOf(t);
    const start = b?.starts.get(t);
    if (!b || !t.look || !t.draped || start === undefined) return;
    const colors = b.mesh.geometry.getAttribute("color");
    const { r, g, b: blue } = colorOf(t);
    const solid = t.over ? (t.look.lift ?? t.look.fill) : t.look.fill;
    for (let i = 0; i < t.draped.triangles.length / 3; i++)
      colors.setXYZW(start + i, r, g, blue, solid);
    colors.needsUpdate = true;
  };

  /** Draws `b`'s borders over, those of one width together. */
  const outline = (b: Batch) => {
    wipe(b);
    const alike = new Map<string, Tint[]>();
    for (const t of b.tints) {
      if (!t.look?.line) continue;
      const key = `${t.look.line} ${t.look.lineOpacity} ${t.look.dashed}`;
      alike.set(key, [...(alike.get(key) ?? []), t]);
    }
    for (const [key, tints] of alike) {
      const look = tints[0]?.look;
      if (!look) continue;
      const at: number[] = [];
      const colors: number[] = [];
      for (const t of tints) {
        const { r, g, b: blue } = colorOf(t);
        for (const line of t.draped?.borders ?? [])
          for (let i = 0; i + 5 < line.length; i += 3) {
            for (const end of [i, i + 3])
              at.push(
                line[end] ?? 0,
                (line[end + 1] ?? 0) + LIFT,
                line[end + 2] ?? 0,
              );
            colors.push(r, g, blue, r, g, blue);
          }
      }
      if (at.length === 0) continue;
      const geometry = new LineSegmentsGeometry();
      geometry.setPositions(at);
      geometry.setColors(colors);
      const drawn = new LineSegments2(geometry, strokeOf(key, look));
      if (look.dashed) drawn.computeLineDistances();
      drawn.renderOrder = b.mesh.renderOrder + 1;
      drawn.layers.set(CLEAR);
      drawn.frustumCulled = false;
      b.lines.add(drawn);
    }
  };

  const strokeOf = (key: string, look: Look) => {
    const had = strokes.get(key);
    if (had) return had;
    const made = new LineMaterial({
      linewidth: look.line,
      opacity: look.lineOpacity,
      vertexColors: true,
      transparent: true,
      depthWrite: false,
      dashed: look.dashed,
      dashSize: 0.8,
      gapSize: 0.5,
      polygonOffset: true,
      polygonOffsetFactor: -4,
      polygonOffsetUnits: -4,
      clippingPlanes: [stage.cut],
    });
    strokes.set(key, made);
    return made;
  };

  const wipe = (b: Batch) => {
    for (const line of b.lines.children)
      if (line instanceof LineSegments2) line.geometry.dispose();
    b.lines.clear();
  };

  /** Lets go of `t`. Its floor goes with its batch, clear until then. */
  const drop = (t: Tint) => {
    gone.add(t);
    queue = queue.filter((q) => q !== t);
    const b = batchOf(t);
    if (!b) return;
    if (t.look) {
      t.look = { ...t.look, fill: 0, lift: 0 };
      paint(t);
    }
    b.tints.delete(t);
    if (b.tints.size > 0) redraw.add(b);
    else {
      wipe(b);
      b.mesh.geometry.dispose();
      over.remove(b.mesh, b.lines);
      batches.delete(b);
      redraw.delete(b);
    }
    stage.repaint();
    later();
  };

  return {
    /** Lays `shape` over the ground, `el` standing for it. */
    lay(el: SVGGElement, shape: MapShape, takes: boolean) {
      const t: Tint = {
        el,
        shape,
        takes,
        look: null,
        over: false,
        draped: null,
      };
      queue.push(t);
      later();
      return {
        look(look: Look) {
          const was = t.look;
          if (was && same(was, look)) return;
          t.look = look;
          changed.add(t);
          const b = batchOf(t);
          if (b) redraw.add(b);
          later();
        },
        drop: () => drop(t),
      };
    },
    /** The topmost tint at `at` that takes the pointer. */
    under(at: Point): Tint | null {
      for (const b of [...batches].reverse())
        for (const t of [...b.tints].reverse())
          if (t.takes && t.draped && covers(t.draped, at)) return t;
      return null;
    },
    /** Lights `t` as the pointer comes onto it, or puts it out. */
    touch(t: Tint, over: boolean) {
      t.over = over;
      changed.add(t);
      later();
    },
    close() {
      live = false;
      for (const b of batches) {
        wipe(b);
        b.mesh.geometry.dispose();
      }
      batches.clear();
      stage.scene.remove(over);
      fill.dispose();
      for (const s of strokes.values()) s.dispose();
      stage.repaint();
    },
  };
}

export type Tints = ReturnType<typeof openTints>;

const same = (a: Look, b: Look) =>
  a.color === b.color &&
  a.fill === b.fill &&
  a.lift === b.lift &&
  a.line === b.line &&
  a.lineOpacity === b.lineOpacity &&
  a.dashed === b.dashed;

/** One pixel, to have the page say what a colour is in. */
let pixel: CanvasRenderingContext2D | null = null;
const read = new Map<string, THREE.Color>();

/** `t`'s colour as it is on the page, whichever way it's written. */
function colorOf(t: Tint): THREE.Color {
  t.el.style.color = t.look?.color ?? "";
  const css = getComputedStyle(t.el).color;
  const had = read.get(css);
  if (had) return had;
  pixel ??= document
    .createElement("canvas")
    .getContext("2d", { willReadFrequently: true });
  const color = new THREE.Color(1, 1, 1);
  if (pixel) {
    pixel.fillStyle = css;
    pixel.fillRect(0, 0, 1, 1);
    const [r = 0, g = 0, b = 0] = pixel.getImageData(0, 0, 1, 1).data;
    color.setRGB(r / 255, g / 255, b / 255, THREE.SRGBColorSpace);
  }
  read.set(css, color);
  return color;
}
