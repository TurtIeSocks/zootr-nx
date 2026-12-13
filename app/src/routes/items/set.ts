import { type Options, setOptions, useItems } from "@/stores/items";

/** Saves `patch` over the current options. */
export const set = (patch: Partial<Options>) =>
  setOptions({ ...useItems.getPath("options"), ...patch });
