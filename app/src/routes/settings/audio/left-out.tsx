import { useCustomSongs } from "@/stores/custom-songs";

/** Props for {@link LeftOut}. */
interface LeftOutProps {
  /** The music folder, or null for the N64 game's songs. */
  folder: string | null;
}

/** The files left out of `folder`, each with why: a whole folder that
 * can't be read names no file. */
export function LeftOut({ folder }: LeftOutProps) {
  const all = useCustomSongs((s) => s.view?.left_out);

  const left = (all ?? []).filter((l) => l.folder === folder);

  if (left.length === 0) return null;

  return (
    <ul className="flex flex-col gap-1 text-ink-muted text-xs">
      {left.map((l) => (
        <li key={l.path}>
          {l.path ? <code>{l.path}</code> : "This folder"} left out: {l.why}
        </li>
      ))}
    </ul>
  );
}
