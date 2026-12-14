import { createContext, use } from "react";
import type { SetKinds } from "@/lib/saved-sets";
import { savedSets } from "@/lib/saved-sets";
import { useSaveDraft } from "@/lib/use-save-config";
import { useShell } from "@/stores/shell";

/** The name Save keeps the draft as, and Delete drops. */
export const NameContext = createContext("");

/** Sets the name, from the field, a pick or a delete. Never changes, so
 * what only sets it doesn't draw as it is typed. */
export const SetNameContext = createContext<(name: string) => void>(() => {});

/** Asks whether to replace the draft with the saved set `name`, or stops
 * asking, for the card of `kind`. */
export const setAsking = (kind: keyof SetKinds, name?: string) =>
  useShell.setPath(`settings.savedSets.${kind}.asking`, name);

/** Loads the saved set picked, names the field for it and closes the
 * replace dialog. */
export function useOpenSet(kind: keyof SetKinds) {
  const setName = use(SetNameContext);
  const store = useSaveDraft();

  return (picked: string) => {
    setAsking(kind);
    setName(picked);
    void store(savedSets(kind).load(picked));
  };
}
