import { usePreview } from "@/features/generate/use-preview";
import { count } from "@/lib/format";

/** How many checks the draft's settings deal, how many of them the shuffle
 * moves, and how many of those hold something other than junk. It reads the
 * count itself, so a settings change redraws this line and not the settings
 * over it. Nothing until the first read comes back. */
export function PreviewLine() {
  const preview = usePreview();

  if (!preview) return null;

  const { checks, shuffled, real } = preview;

  return (
    <p className="text-[13px] text-ink-faint">
      {count(checks, "check")} ·{" "}
      <b className="font-medium text-ink-muted">{shuffled} shuffled</b> · {real}{" "}
      with a real item
    </p>
  );
}
