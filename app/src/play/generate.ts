import { isShareCode } from "@/lib/format";
import { generateRun } from "@/stores/run-play";

/** The digits in `text`: a seed is a whole number, and a share code goes in
 * its own dialog, so it has no place in the seed box. */
export const digits = (text: string) =>
  isShareCode(text) ? "" : text.replace(/\D/g, "");

/** Generates run `id`'s seed, a random one, as Find's Generate does. Does
 * nothing when `blocked` says why it can't. */
export function generateTyped(id: string, blocked: string) {
  if (!blocked) void generateRun(id, null);
}
