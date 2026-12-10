import { downloadDir, join } from "@tauri-apps/api/path";
import { save } from "@tauri-apps/plugin-dialog";

/** What a save dialog offers to save as. */
export interface FileKind {
  name: string;
  extensions: string[];
}

/** A zip. */
export const ZIP: FileKind = { name: "Zip", extensions: ["zip"] };

/** A text file. */
export const TEXT: FileKind = { name: "Text", extensions: ["txt"] };

/** Asks where to save a file of `kind` called `name`, starting in the
 * downloads folder. Nothing back means the player cancelled. */
export async function askSavePath(
  name: string,
  kind: FileKind,
): Promise<string | undefined> {
  const dir = await downloadDir().catch(() => undefined);
  const path = await save({
    defaultPath: dir ? await join(dir, name) : name,
    filters: [kind],
  });
  return path ?? undefined;
}
