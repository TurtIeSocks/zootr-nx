import { useLiveReads } from "@/routes/dev/use-live-actors";

/** Keeps the live list read, and the hidden actors hidden after each
 * load, whichever tab is open. Shows nothing. */
export function LiveReads() {
  useLiveReads();

  return null;
}
