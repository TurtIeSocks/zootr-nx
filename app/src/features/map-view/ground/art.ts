import * as THREE from "three";
import type { Box } from "@/lib/map/levels";
import { schemeUrl } from "@/lib/platform";

/** How far past the map's art its ground still shows, in m: Link climbs
 * the foot of what's around it. */
const PAST = 6;

/** The mask's width in pixels: about 1 m each on the largest map. */
const WIDE = 512;

/** The tallest picture drawn here, in pixels: a dungeon's floors go one
 * under the other. */
const TALL = 8192;

/** The map's art, and where it reaches. */
export interface Art {
  art: THREE.Texture;
  /** How many floors' pictures it holds, one under the other. */
  floors: number;
  /** Where an area's reaches. A dungeon's ground is cut to its rooms. */
  mask: THREE.Texture | null;
}

/** `img` grown by {@link PAST} on every side of what it draws. */
function grown(img: HTMLImageElement, [, , w, d]: Box) {
  const canvas = document.createElement("canvas");
  canvas.width = WIDE;
  canvas.height = Math.round((WIDE * d) / w);
  const on = canvas.getContext("2d");
  const m = WIDE / w;
  for (const past of [0, PAST / 2, PAST])
    for (let turn = 0; turn < 24; turn++) {
      const a = (turn * Math.PI) / 12;
      const [x, y] = [Math.cos(a) * past * m, Math.sin(a) * past * m];
      on?.drawImage(img, x, y, canvas.width, canvas.height);
    }
  return canvas;
}

/** Picture `name`. */
const load = (name: string): Promise<HTMLImageElement> =>
  // The webview would take a picture it holds from the 2D map's, which was
  // asked for with no leave to read its pixels.
  new THREE.ImageLoader().loadAsync(
    `${schemeUrl("zootr-map", `${name}.png`)}?ground`,
  );

/** `texture`, whose picture starts at the top as the map's z does. */
function upright<T extends THREE.Texture>(texture: T) {
  texture.flipY = false;
  texture.needsUpdate = true;
  return texture;
}

/** `made` as the map's colors. */
function colors(made: HTMLImageElement | HTMLCanvasElement) {
  const art = upright(new THREE.Texture(made));
  art.colorSpace = THREE.SRGBColorSpace;
  art.anisotropy = 8;
  // Or each floor's edge would show the far one's.
  art.wrapS = art.wrapT = THREE.ClampToEdgeWrapping;
  return art;
}

/** An area's picture `name`, over `frame`. */
export async function areaArt(name: string, frame: Box): Promise<Art> {
  const img = await load(name);
  const mask = upright(new THREE.CanvasTexture(grown(img, frame)));
  // A ridge seen edge-on would read the smallest copy, which is part map
  // all over.
  mask.generateMipmaps = false;
  mask.minFilter = THREE.LinearFilter;
  return { art: colors(img), floors: 1, mask };
}

/** Whether an area's picture `name`, over `frame`, draws anything at a spot
 * (x, z). */
export async function drawnOn(name: string, [left, top, w, d]: Box) {
  const img = await load(name);
  const canvas = document.createElement("canvas");
  canvas.width = WIDE;
  canvas.height = Math.round((WIDE * d) / w);
  const on = canvas.getContext("2d", { willReadFrequently: true });
  on?.drawImage(img, 0, 0, canvas.width, canvas.height);
  const all = on?.getImageData(0, 0, canvas.width, canvas.height).data;
  return (x: number, z: number) => {
    const u = Math.floor(((x - left) / w) * canvas.width);
    const v = Math.floor(((z - top) / d) * canvas.height);
    return (all?.[(v * canvas.width + u) * 4 + 3] ?? 0) > 127;
  };
}

/** A dungeon's: the pictures of each floor of `floors`, the lowest first,
 * each floor's own over each other, bottom to top. A floor whose pictures
 * don't load is left clear. None where nothing loads. */
export async function dungeonArt(floors: string[][]): Promise<Art | null> {
  const got = await Promise.all(
    floors.map((names) =>
      Promise.all(names.map((name) => load(name).catch(() => null))),
    ),
  );
  const sizes = got.flat().flatMap((img) => img ?? []);
  const wide = Math.max(0, ...sizes.map((img) => img.naturalWidth));
  const deep = Math.max(0, ...sizes.map((img) => img.naturalHeight));
  if (!wide || !deep) return null;
  const small = Math.min(1, TALL / (deep * floors.length));
  const canvas = document.createElement("canvas");
  const [w, h] = [Math.round(wide * small), Math.round(deep * small)];
  canvas.width = w;
  canvas.height = h * floors.length;
  const on = canvas.getContext("2d");
  for (const [i, images] of got.entries())
    for (const img of images) if (img) on?.drawImage(img, 0, i * h, w, h);
  return { art: colors(canvas), floors: floors.length, mask: null };
}

/** Lets go of `art`. */
export function dropArt(art: Art | null) {
  art?.art.dispose();
  art?.mask?.dispose();
}
