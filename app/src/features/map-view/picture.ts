import { schemeUrl } from "@/lib/platform";

/** How wide a picture's read, in pixels: about 1 m each on the largest
 * map. */
const WIDE = 512;

/** Picture `name`, its pixels free to read. */
export const loadPicture = (name: string): Promise<HTMLImageElement> =>
  new Promise((done, failed) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => done(img);
    img.onerror = () => failed(new Error(`${name} didn't load`));
    // The webview would take a picture it holds from the 2D map's, which was
    // asked for with no leave to read its pixels.
    img.src = `${schemeUrl("zootr-map", `${name}.png`)}?ground`;
  });

/** What pictures laid over each other draw on, `wide` by `tall`. */
export interface Drawn {
  wide: number;
  tall: number;
  /** Whether any of them draws at pixel (`x`, `y`). */
  at: (x: number, y: number) => boolean;
}

/** Reads where `images`, all of one shape, draw anything. */
export function readDrawn(images: HTMLImageElement[]): Drawn {
  const [{ naturalWidth: w, naturalHeight: h } = new Image()] = images;
  const canvas = document.createElement("canvas");
  canvas.width = WIDE;
  canvas.height = Math.round((WIDE * h) / w);
  const { width: wide, height: tall } = canvas;
  const on = canvas.getContext("2d", { willReadFrequently: true });
  for (const img of images) on?.drawImage(img, 0, 0, wide, tall);
  const all = on?.getImageData(0, 0, wide, tall).data;
  return {
    wide,
    tall,
    at: (x, y) => (all?.[(y * wide + x) * 4 + 3] ?? 0) > 127,
  };
}
