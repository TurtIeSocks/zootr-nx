import type { Release } from "@/bindings";

/** A target as the form edits it: every field a string. */
export interface Draft {
  name: string;
  app: string;
  /** One launch argument per row. */
  args: string;
  mod_dir: string;
  save_dir: string;
  line_file: string;
  /** One settings line per row. */
  lines: string;
  control: string;
  bridge: string;
  /** One env line per row. */
  env: string;
  /** One harness env line per row. */
  harness_env: string;
  /** One rebuild command argument per row. */
  rebuild_command: string;
  manifest: string;
  /** The build the target runs, "" for either. */
  release: Release | "";
}
