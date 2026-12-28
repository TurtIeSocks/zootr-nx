import * as THREE from "three";
import type { Box, Point } from "@/lib/map/levels";
import type { Art } from "./art";
import { AROUND, standBy } from "./footing";
import { fromAbove, numbers } from "./from-above";
import {
  change,
  type Dressed,
  dress,
  dressed,
  dropMeshes,
  type Meshes,
  meshes,
  plans,
  SEEN,
  TREES,
  undress,
} from "./geometry";
import type { GroundData, SkinData, There } from "./load";
import { type GroundLook, LOOKS, materials } from "./materials";
import type { Band } from "./mesh";
import {
  about,
  axes,
  eye,
  FOV,
  HALF,
  type Sight,
  type Spot,
  whole,
} from "./sight";

/** What to draw of the ground: its state, and what the Debug menu says. */
export interface Shown {
  there: There;
  look: GroundLook;
  lines: boolean;
  water: boolean;
  unseen: boolean;
  hills: boolean;
  art: Art | null;
  /** What its walls look like: plain for none. */
  skins: SkinData | null;
  /** Hides everything above this height, in m, marks included. */
  cut: number | undefined;
  /** The floor shown alone: its ground's, whatever marks stand on it. */
  band: Band;
}

/** The ground under a pixel. */
export interface Hit {
  at: Point;
  /** How steep it is, in degrees. */
  slope: number;
}

/** How many pixels wide each spot is that tells what's behind ground. */
const SMALL = 4;

/** How far over its spot a mark is looked for, and how much nearer the
 * ground in front has to be, in m. */
const ABOVE = 0.5;
const BEFORE = 1.5;

/** The most pixels round a click a footing is looked for in. */
const WIDEST = 150;

/** What's drawn, over which frame. */
interface Scene {
  ground: GroundData;
  frame: Box;
  made: Meshes;
  /** Its pieces as the game draws them, in place of the ground's own. */
  dressed: Dressed | null;
  /** What of it is there: none until told. */
  there: There | null;
  /** The whole map. */
  home: Sight;
}

/** Each area's last view, by name, while the window's open. */
const kept = new Map<string, Sight>();

/** The 3D picture in `el`. It draws once for each change, and nothing in
 * between. */
export function openStage(el: HTMLElement) {
  const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  renderer.autoClear = false;
  const canvas = renderer.domElement;
  el.prepend(canvas);
  const m = materials();
  const above = fromAbove(renderer, m);
  const camera = new THREE.PerspectiveCamera(FOV);
  camera.matrixAutoUpdate = false;
  const scene = new THREE.Scene();
  /** Hides what's over the cut, for what isn't the ground. */
  const cut = new THREE.Plane(new THREE.Vector3(0, -1, 0), Number.MAX_VALUE);
  /** The height above which marks hide too. */
  let marks = Number.MAX_VALUE;
  renderer.localClippingEnabled = true;
  const watching = new Set<() => void>();
  const placing = new Set<() => void>();
  const clicking = new Set<(e: PointerEvent) => boolean>();
  // Where every pixel's ground is, drawn again only once asked for after
  // the view changed.
  const where = numbers(1, 1);
  const read = new Float32Array(4);
  // The same, small, to tell what ground is in front of a mark.
  const front = numbers(1, 1);
  let fresh = false;

  let shown: Scene | null = null;
  let area = "";
  let sight: Sight = { at: [0, 0, 0], far: 1, yaw: 0, tilt: 0 };
  let frame = 0;
  let moved = true;
  let pinned = false;
  /** From the map to the picture. */
  const onto = new THREE.Matrix4();

  /** Puts the camera where `sight` has it, taking in all of the map. */
  const aim = () => {
    const from = eye(sight);
    const [right, top, back] = axes(sight).map((v) => new THREE.Vector3(...v));
    camera.matrix.makeBasis(
      right as THREE.Vector3,
      top as THREE.Vector3,
      back as THREE.Vector3,
    );
    camera.matrix.setPosition(...from);
    camera.matrixWorldNeedsUpdate = true;
    if (!shown) return;
    const [x, z, w, d] = shown.frame;
    const [low, high] = shown.ground.head.heights;
    const box = new THREE.Box3(
      new THREE.Vector3(x - w, low ?? 0, z - d),
      new THREE.Vector3(x + w * 2, high ?? 0, z + d * 2),
    );
    const ball = box.getBoundingSphere(new THREE.Sphere());
    const at = new THREE.Vector3(...from);
    camera.near = Math.max(0.2, box.distanceToPoint(at) * 0.95);
    camera.far = at.distanceTo(ball.center) + ball.radius;
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
    onto.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
  };

  /** Where each pixel's ground is, drawn into `target`: through trees, or
   * the `trees` themselves too. */
  const locate = (target: THREE.WebGLRenderTarget, trees = false) => {
    aim();
    camera.layers.set(SEEN);
    if (trees) camera.layers.enable(TREES);
    scene.overrideMaterial = m.where;
    renderer.setRenderTarget(target);
    renderer.setClearColor(0, 0);
    renderer.clear();
    renderer.render(scene, camera);
    renderer.setRenderTarget(null);
    scene.overrideMaterial = null;
  };

  const draw = () => {
    cancelAnimationFrame(frame);
    frame = 0;
    aim();
    renderer.setClearColor(0, 0);
    renderer.clear();
    if (!shown) return;
    camera.layers.enableAll();
    // The pointer still reads the ground's own.
    const { ground, trees } = shown.made;
    ground.visible = trees.visible = !shown.dressed;
    renderer.render(scene, camera);
    ground.visible = trees.visible = true;
    if (!moved) return;
    moved = false;
    for (const tell of placing) tell();
  };
  const repaint = () => {
    frame ||= requestAnimationFrame(draw);
  };
  const again = () => {
    fresh = false;
    moved = true;
    repaint();
    for (const tell of watching) tell();
  };

  /** Looks from above again, after what it would see has changed. */
  const survey = () => {
    if (!shown) return;
    const [low, high] = shown.ground.head.heights;
    above.look(shown.made, shown.frame, [low ?? 0, high ?? 0]);
  };

  const size = () => {
    const { clientWidth: w, clientHeight: h } = el;
    renderer.setSize(w, h);
    where.setSize(Math.max(w, 1), Math.max(h, 1));
    front.setSize(Math.ceil(w / SMALL) || 1, Math.ceil(h / SMALL) || 1);
    camera.aspect = w / h || 1;
    again();
    // Sizing it cleared it.
    draw();
  };
  size();
  const watch = new ResizeObserver(size);
  watch.observe(el);
  const back = () => {
    survey();
    again();
  };
  canvas.addEventListener("webglcontextrestored", back);

  /** Draws the ground in the looks of `data`, or its own for none. */
  const wear = (on: Scene, data: SkinData | null, changed: boolean) => {
    const same = (on.dressed?.data ?? null) === data;
    if (!same && on.dressed) {
      scene.remove(on.dressed.skins, on.dressed.bare);
      undress(on.dressed);
      on.dressed = null;
    }
    if (!same && data) {
      on.dressed = dressed(on.made, data, m);
      scene.add(on.dressed.skins, on.dressed.bare);
      m.uniforms.skins.value = on.dressed.pictures;
    }
    if (on.dressed && on.there && (changed || !same))
      dress(on.dressed, on.there);
  };

  const clear = () => {
    if (!shown) return;
    wear(shown, null, false);
    scene.remove(...Object.values(shown.made));
    dropMeshes(shown.made);
    m.uniforms.plans.value?.dispose();
    m.uniforms.plans.value = null;
    shown = null;
  };

  /** `p` on the picture, in pixels from its top left, and how far in: none
   * for one behind the eye. */
  const point = new THREE.Vector4();
  const onPicture = ([x, y, z]: Point) => {
    point.set(x, y, z, 1).applyMatrix4(onto);
    // Nor for one whose height isn't known.
    if (!(point.w > 0)) return null;
    return [
      ((point.x / point.w + 1) / 2) * el.clientWidth,
      ((1 - point.y / point.w) / 2) * el.clientHeight,
    ] as [number, number];
  };

  const s = {
    el,
    canvas,
    scene,
    cut,
    /** How many times as wide as high it is. */
    aspect: () => camera.aspect,
    sight: () => sight,
    /** The view of the whole map. */
    home: () => shown?.home ?? sight,
    /** Looks from `next`, and keeps it for when this area comes back. */
    turn(next: Sight) {
      sight = next;
      if (shown) kept.set(area, next);
      again();
    },
    /** Keeps the zoom from one area to the next, while the game turns it. */
    pin(on: boolean) {
      pinned = on;
    },
    /** Shows `at` through the ground in front of it, or nothing. */
    reveal(at: Point | null) {
      const u = m.uniforms;
      const shows = at ? 1 : 0;
      const same = u.shows.value === shows;
      if (at) u.link.value.set(...at);
      u.shows.value = shows;
      // A view that moves with him draws itself.
      if (!same) again();
    },
    /** Calls `tell` whenever the view changes. Returns what stops it. */
    watch(tell: () => void) {
      watching.add(tell);
      return () => {
        watching.delete(tell);
      };
    },
    /** Calls `tell` as the picture is drawn from a new view. Returns what
     * stops it. */
    placed(tell: () => void) {
      placing.add(tell);
      return () => {
        placing.delete(tell);
      };
    },
    /** Offers each click on the ground to `take`, which says if it took it.
     * Returns what stops it. */
    clicks(take: (e: PointerEvent) => boolean) {
      clicking.add(take);
      return () => {
        clicking.delete(take);
      };
    },
    /** Whether anything on the ground took the click `e`. */
    clicked: (e: PointerEvent) => [...clicking].some((take) => take(e)),
    /** Draws the same view again, for a change to what's on the ground. */
    repaint,
    /** Where `p` shows: none for one behind the eye or cut away. */
    project: (p: Point) => (p[1] > marks ? null : onPicture(p)),
    /** Which of `points` have ground in front of them. */
    hidden(points: Point[]): boolean[] {
      if (!shown) return points.map(() => false);
      locate(front, true);
      const [w, h] = [front.width, front.height];
      const seen = new Float32Array(w * h * 4);
      renderer.readRenderTargetPixels(front, 0, 0, w, h, seen);
      const from = eye(sight);
      const off = (x: number, y: number, z: number) =>
        Math.hypot(x - from[0], y - from[1], z - from[2]);
      return points.map(([x, y, z]) => {
        const p = onPicture([x, y + ABOVE, z]);
        if (!p) return false;
        const far = off(x, y, z) * 0.99 - BEFORE;
        const [px, py] = [
          Math.floor(p[0] / SMALL),
          h - 1 - Math.floor(p[1] / SMALL),
        ];
        // Beside it too: ground seen edge on is far off a pixel away.
        for (const i of [px - 1, px, px + 1])
          for (const j of [py - 1, py, py + 1]) {
            if (i < 0 || j < 0 || i >= w || j >= h) return false;
            const k = (j * w + i) * 4;
            const [a = 0, b = 0, c = 0] = seen.subarray(k, k + 3);
            if (!(a || b || c) || off(a, b, c) >= far) return false;
          }
        return true;
      });
    },
    /** Takes `ground`, area `name`'s, over `over`, in place of the last:
     * {@link set} draws it. */
    show(name: string, ground: GroundData, over: Box) {
      clear();
      const { spread, float, steepest } = ground.head;
      const [low, high] = [spread[0] ?? 0, spread[1] ?? 0];
      const made = meshes(ground.body, m);
      scene.add(made.ground, made.trees, made.water, made.unseen);
      const home = whole(over, (low + high) / 2, camera.aspect);
      shown = {
        ground,
        frame: over,
        made,
        dressed: null,
        there: null,
        home,
      };
      const u = m.uniforms;
      u.plans.value = plans(ground.head, ground.body);
      u.planned.value = u.plans.value ? 1 : 0;
      const planned = ground.head.plans?.frame ?? over;
      u.planFrame.value.fromArray(planned.map((v) => v ?? 0));
      u.frame.value.set(...over);
      u.range.value.set(low, high);
      u.swims.value = float ?? 0;
      u.steepest.value = steepest ?? 0;
      const tops = ground.head.floors.map((f) => f.top ?? Number.MAX_VALUE);
      u.tops.value = u.tops.value.map((_, i) => tops[i] ?? Number.MAX_VALUE);
      const next = kept.get(name) ?? home;
      sight = pinned && area ? { ...next, far: sight.far } : next;
      area = name;
    },
    /** Draws nothing. */
    clear() {
      clear();
      again();
    },
    /** Draws it as `to` says. */
    set(to: Shown) {
      const { there, look, lines, water, unseen, hills, art, band } = to;
      const u = m.uniforms;
      u.look.value = LOOKS.indexOf(look);
      u.lines.value = lines ? 1 : 0;
      u.depths.value = water ? 1 : 0;
      u.art.value = art?.art ?? null;
      u.mask.value = art?.mask ?? null;
      u.hasArt.value = art ? 1 : 0;
      u.floors.value = art?.floors ?? 1;
      u.masked.value = !hills && art?.mask ? 1 : 0;
      marks = to.cut ?? Number.MAX_VALUE;
      const top = Math.min(marks, band.high ?? Number.MAX_VALUE);
      u.cut.value = cut.constant = top;
      u.base.value = band.low ?? -Number.MAX_VALUE;
      u.alone.value = band.at;
      if (shown) {
        const changed = shown.there !== there;
        if (changed)
          change(shown.made, shown.ground.head, shown.ground.body, there);
        shown.there = there;
        wear(shown, to.skins, changed);
        shown.made.water.visible = water;
        shown.made.unseen.visible = unseen;
      }
      survey();
      again();
    },
    /** The ground at `spot`, none where there's none. */
    hit([x, y]: Spot): Hit | null {
      if (!shown) return null;
      if (!fresh) {
        locate(where);
        fresh = true;
      }
      const [w, h] = [where.width, where.height];
      const px = Math.min(Math.floor(((x + 1) / 2) * w), w - 1);
      const py = Math.min(Math.floor(((y + 1) / 2) * h), h - 1);
      read.fill(Number.NaN);
      renderer.readRenderTargetPixels(where, px, py, 1, 1, read);
      const [a = 0, b = 0, c = 0, slope = 0] = read;
      // Where nothing was drawn, all four are 0.
      return a || b || c ? { at: [a, b, c], slope } : null;
    },
    /** The ground at `spot`, or by it where Link can't stand on it. */
    footing(spot: Spot): Hit | null {
      const hit = s.hit(spot);
      const most = m.uniforms.steepest.value;
      if (!hit || hit.slope <= most) return hit;
      const [w, h] = [where.width, where.height];
      const from = eye(sight);
      const far = Math.hypot(...hit.at.map((v, i) => v - (from[i] ?? 0)));
      const r = Math.min(Math.ceil((AROUND * h) / (2 * HALF * far)), WIDEST);
      const [x, y] = [((spot[0] + 1) / 2) * w, ((spot[1] + 1) / 2) * h];
      const [left, low] = [x - r, y - r].map((v) => Math.max(Math.floor(v), 0));
      const wide = Math.min(Math.ceil(x + r), w) - (left ?? 0);
      const high = Math.min(Math.ceil(y + r), h) - (low ?? 0);
      const seen = new Float32Array(wide * high * 4);
      renderer.readRenderTargetPixels(
        where,
        left ?? 0,
        low ?? 0,
        wide,
        high,
        seen,
      );
      return standBy(seen, hit, most) ?? hit;
    },
    /** Turns about the ground in the picture's middle from here on. */
    center() {
      const at = s.hit([0, 0])?.at;
      if (at) sight = about(sight, at);
      return sight.at;
    },
    close() {
      cancelAnimationFrame(frame);
      watch.disconnect();
      canvas.removeEventListener("webglcontextrestored", back);
      clear();
      above.dispose();
      where.dispose();
      front.dispose();
      renderer.dispose();
      canvas.remove();
    },
  };
  return s;
}

export type Stage = ReturnType<typeof openStage>;
