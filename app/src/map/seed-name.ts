import type { SeedLabel } from "@/bindings";

/** The installed seed, as History lists it: its number, then its name. */
export const seedName = (seed: SeedLabel) =>
  seed.name ? `seed ${seed.id}, ${seed.name}` : `seed ${seed.id}`;
