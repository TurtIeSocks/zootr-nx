import * as THREE from "three";
import type { Box } from "@/lib/map/levels";
import { type Art, dropArt } from "./art";
import { fromAbove, numbers } from "./from-above";
import { dropMeshes, type Meshes, meshes, SEEN } from "./geometry";
import type { GroundData } from "./load";
import { type GroundLook, LOOKS, materials } from "./materials";
import {
  about,
  axes,
  eye,
  FOV,
  type Point,
  type Sight,
  type Spot,
  whole,
} from "./sight";

/** What the Debug menu says to draw. */
export interface Shown {
  look: GroundLook;
  lines: boolean;
  water: boolean;
  unseen: boolean;
  hills: boolean;
  /** Hides everything above this height, in m. */
  cut: number | undefined;
}

/** The ground under a pixel. */
export interface Hit {
  at: Point;
  /** How steep it is, in degrees. */
  slope: number;
}

/** What's drawn, over which frame. */
interface Scene {
  ground: GroundData;
  frame: Box;
  made: Meshes;
  art: Art | null;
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
  const watching = new Set<() => void>();
  // Where every pixel's ground is, drawn again only once asked for after
  // the view changed.
  const where = numbers(1, 1);
  const read = new Float32Array(4);
  let fresh = false;

  let shown: Scene | null = null;
  let area = "";
  let sight: Sight = { at: [0, 0, 0], far: 1, yaw: 0, tilt: 0 };
  let frame = 0;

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
  };

  const draw = () => {
    cancelAnimationFrame(frame);
    frame = 0;
    aim();
    renderer.setClearColor(0, 0);
    renderer.clear();
    if (!shown) return;
    camera.layers.enableAll();
    renderer.render(scene, camera);
  };
  const again = () => {
    fresh = false;
    frame ||= requestAnimationFrame(draw);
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

  const clear = () => {
    if (!shown) return;
    scene.clear();
    dropMeshes(shown.made);
    dropArt(shown.art);
    shown = null;
  };

  const s = {
    canvas,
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
    /** Calls `tell` whenever the view changes. Returns what stops it. */
    watch(tell: () => void) {
      watching.add(tell);
      return () => {
        watching.delete(tell);
      };
    },
    /** Draws `ground`, area `name`'s, over `over`, in place of the last. */
    show(name: string, ground: GroundData, over: Box, art: Art | null) {
      clear();
      const { spread, float, steepest } = ground.head;
      const [low, high] = [spread[0] ?? 0, spread[1] ?? 0];
      const made = meshes(ground.head, ground.body, m);
      scene.add(made.ground, made.water, made.unseen);
      const home = whole(over, (low + high) / 2, camera.aspect);
      shown = { ground, frame: over, made, art, home };
      const u = m.uniforms;
      u.frame.value.set(...over);
      u.range.value.set(low, high);
      u.swims.value = float ?? 0;
      u.steepest.value = steepest ?? 0;
      u.art.value = art?.art ?? null;
      u.mask.value = art?.mask ?? null;
      u.hasArt.value = art ? 1 : 0;
      area = name;
      sight = kept.get(name) ?? home;
    },
    /** Draws nothing. */
    clear() {
      clear();
      again();
    },
    /** Draws it as `to` says. */
    set({ look, lines, water, unseen, hills, cut }: Shown) {
      const u = m.uniforms;
      u.look.value = LOOKS.indexOf(look);
      u.lines.value = lines ? 1 : 0;
      u.depths.value = water ? 1 : 0;
      u.masked.value = !hills && shown?.art ? 1 : 0;
      u.cut.value = cut ?? Number.MAX_VALUE;
      if (shown) {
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
        aim();
        camera.layers.set(SEEN);
        scene.overrideMaterial = m.where;
        renderer.setRenderTarget(where);
        renderer.setClearColor(0, 0);
        renderer.clear();
        renderer.render(scene, camera);
        renderer.setRenderTarget(null);
        scene.overrideMaterial = null;
        // The picture and what's read share one depth: it's drawn again.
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
      renderer.dispose();
      canvas.remove();
    },
  };
  return s;
}

export type Stage = ReturnType<typeof openStage>;
