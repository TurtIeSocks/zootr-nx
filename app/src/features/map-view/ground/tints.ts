import * as THREE from "three";
import { LineMaterial } from "three/examples/jsm/lines/LineMaterial.js";
import { LineSegments2 } from "three/examples/jsm/lines/LineSegments2.js";
import { LineSegmentsGeometry } from "three/examples/jsm/lines/LineSegmentsGeometry.js";
import type { MapShape } from "@/bindings";
import type { Laid, Look } from "@/features/map-view/view-3d";
import type { Point } from "@/lib/map/levels";
import { toast } from "@/lib/toast";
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
  shape: MapShape | null;
  /** Whether it takes the pointer. */
  takes: boolean;
  look: Look | null;
  /** The pointer's on it. */
  over: boolean;
  draped: Draped | null;
  /** Its shape is being laid out, and whether it has another since. */
  busy: boolean;
  stale: boolean;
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
  /** A button is down, and the tints with another shape since. */
  let held = false;
  const waiting = new Set<Tint>();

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
    for (const t of fresh) t.busy = true;
    if (fresh.length > 0)
      lay(fresh.flatMap((t) => t.shape ?? []))
        .then((made) => live && add(fresh, made))
        .catch((e) => live && toast.error(e))
        .finally(() => {
          for (const t of fresh) t.busy = false;
          for (const t of fresh.filter((t) => t.stale)) ask(t);
        });
    for (const t of changed) paint(t);
    for (const b of redraw) outline(b);
    if (changed.size + redraw.size > 0) stage.repaint();
    changed.clear();
    redraw.clear();
  };

  /** Has `t`'s shape laid out, one at a time. A drag gives a shape a new
   * one each frame, and a river's takes a third of a second: the tint shown
   * stays till it's let go. */
  const ask = (t: Tint) => {
    t.stale = t.busy;
    if (t.busy || gone.has(t)) return;
    if (held && t.draped) {
      waiting.add(t);
      return;
    }
    if (!queue.includes(t)) queue.push(t);
    later();
  };

  const add = (tints: Tint[], made: Draped[]) => {
    const kept = tints.flatMap((t, i) => {
      // One dropped while it was laid out never draws.
      if (gone.has(t)) return [];
      leave(t);
      t.draped = made[i] ?? null;
      return t.draped ? [t] : [];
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

  /** Colours `t`'s floor as it looks now, or as solid as told. */
  const paint = (t: Tint, solid = solidOf(t)) => {
    const b = batchOf(t);
    const start = b?.starts.get(t);
    if (!b || !t.look || !t.draped || start === undefined) return;
    const colors = b.mesh.geometry.getAttribute("color");
    const { r, g, b: blue } = colorOf(t);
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

  /** Takes `t` off the ground. Its floor goes with its batch, clear until
   * then. */
  const leave = (t: Tint) => {
    const b = batchOf(t);
    if (!b) return;
    paint(t, 0);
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

  const drop = (t: Tint) => {
    gone.add(t);
    waiting.delete(t);
    queue = queue.filter((q) => q !== t);
    leave(t);
  };

  return {
    /** Lays a shape over the ground, once it has one, `el` standing for
     * it. */
    lay(el: SVGGElement): Laid {
      const t: Tint = {
        el,
        shape: null,
        takes: false,
        look: null,
        over: false,
        draped: null,
        busy: false,
        stale: false,
      };
      return {
        shape(shape, takes) {
          t.shape = shape;
          t.takes = takes;
          ask(t);
        },
        look(look) {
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
    /** A button went down on the map, or up. */
    hold(down: boolean) {
      held = down;
      if (held) return;
      const all = [...waiting];
      waiting.clear();
      for (const t of all) ask(t);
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

/** How solid `t`'s floor is, brighter with the pointer on it. */
const solidOf = ({ look, over }: Tint) =>
  (over ? look?.lift : undefined) ?? look?.fill ?? 0;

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
