import { usePreview } from "@/features/generate/use-preview";
import { count } from "@/lib/format";

/** How many checks the draft's settings deal, how many of them the shuffle
 * moves, and how many of those hold something other than junk. It reads the
 * count itself, so a settings change redraws this line and not the settings
 * over it. Empty until the first read comes back, at the height it keeps, so
 * the page under it doesn't jump. */
export function PreviewLine() {
  const preview = usePreview();

  return (
    <p className="min-h-5 text-[13px] text-ink-faint">
      {preview && (
        <>
          {count(preview.checks, "check")} ·{" "}
          <b className="font-medium text-ink-muted">
            {preview.shuffled} shuffled
          </b>{" "}
          · {preview.real} with a real item
        </>
      )}
    </p>
  );
}
