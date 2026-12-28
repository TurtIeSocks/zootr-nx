import type { commands } from "@/bindings";
import { call } from "@/lib/api";
import { schemeUrl } from "@/lib/platform";

/** The squares of ground `asked` says where to read, seven numbers each. */
export async function readSquares(
  asked: ReturnType<typeof commands.mapPaint>,
): Promise<Float32Array> {
  const got = await fetch(schemeUrl("zootr-map", await call(asked)));
  if (!got.ok) throw new Error("Couldn't read the paint");
  return new Float32Array(await got.arrayBuffer());
}
