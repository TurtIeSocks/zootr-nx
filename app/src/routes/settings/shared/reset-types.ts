/** One way to reset: what it runs, and whether it would change anything. */
export interface Reset {
  run: () => Promise<unknown>;
  changes: boolean;
}

/** How a page's resets read. */
export interface ResetWords {
  /** What Reset to Defaults does. */
  defaults: string;
  /** What Reset to This Seed does, given the seed in words. */
  seed: (the: string) => string;
  /** What the page holds, for "Already this seed's …". */
  noun: string;
}
