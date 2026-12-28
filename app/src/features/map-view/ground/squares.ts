import type { commands } from "@/bindings";
import { call } from "@/lib/api";
import { schemeUrl } from "@/lib/platform";

/** The squares of ground `asked` says where to read, seven numbers each. */
export async function readSquares(
  asked: ReturnType<typeof commands.mapPaint>,
): Promise<Float32Array> {
  return readBody(await call(asked));
}

/** The squares served at `at`, once. */
export async function readBody(at: string): Promise<Float32Array> {
  const got = await fetch(schemeUrl("zootr-map", at));
  if (!got.ok) throw new Error("Couldn't read the paint");
  return new Float32Array(await got.arrayBuffer());
}
