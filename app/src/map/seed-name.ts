import type { SeedLabel } from "@/bindings";

/** A seed, as History lists it: its number, then its name. */
export const seedName = (seed: SeedLabel) =>
  seed.name ? `seed ${seed.id}, ${seed.name}` : `seed ${seed.id}`;

/** A card's `hash@version@seed` key's check and seed, the open run's. */
export function unkey(key: string): [string, number | null] {
  const [hash = "", , seed] = key.split("@");
  return [hash, seed === "null" || !seed ? null : Number(seed)];
}
