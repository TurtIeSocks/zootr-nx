import * as THREE from "three";
import type { Box } from "@/lib/map/levels";
import { schemeUrl } from "@/lib/platform";

/** How far past the map's art its ground still shows, in m: Link climbs
 * the foot of what's around it. */
const PAST = 6;

/** The mask's width in pixels: about 1 m each on the largest map. */
const WIDE = 512;

/** The map's art, and where it reaches. */
export interface Art {
  art: THREE.Texture;
  mask: THREE.Texture;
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

/** Picture `name`, over `frame`. */
export async function loadArt(name: string, frame: Box): Promise<Art> {
  const url = schemeUrl("zootr-map", `${name}.png`);
  // The webview would take a picture it holds from the 2D map's, which was
  // asked for with no leave to read its pixels.
  const art = await new THREE.TextureLoader().loadAsync(`${url}?ground`);
  art.colorSpace = THREE.SRGBColorSpace;
  art.anisotropy = 8;
  const mask = new THREE.CanvasTexture(grown(art.image, frame));
  // A ridge seen edge-on would read the smallest copy, which is part map
  // all over.
  mask.generateMipmaps = false;
  mask.minFilter = THREE.LinearFilter;
  // The map's pictures and its z both start at the top.
  art.flipY = mask.flipY = false;
  return { art, mask };
}

/** Lets go of `art`. */
export function dropArt(art: Art | null) {
  art?.art.dispose();
  art?.mask.dispose();
}
