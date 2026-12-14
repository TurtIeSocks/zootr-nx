import { EyeOff } from "lucide-react";
import { Button } from "@/components/ui/button";
import { SpoilerBody } from "@/routes/spoiler/spoiler-body";
import { useSeeds } from "@/stores/seeds";
import { useShell } from "@/stores/shell";

/** Props for {@link SpoilerSheet}. */
interface SpoilerSheetProps {
  /** The seed's history id. */
  id: number;
}

/** A seed's spoiler, covered until revealed when it's the installed seed's
 * (once per seed), so nobody sees the seed they're playing by accident. */
export function SpoilerSheet({ id }: SpoilerSheetProps) {
  const installed = useSeeds((s) => s.history.installed?.id);
  const [revealed, setRevealed] = useShell.usePath("revealed");

  return id === installed && revealed !== id ? (
    <Cover onReveal={() => setRevealed(id)} />
  ) : (
    <SpoilerBody key={id} id={id} />
  );
}

/** Props for {@link Cover}. */
interface CoverProps {
  onReveal: () => void;
}

/** Hides the spoiler of the seed being played, so a stray click doesn't
 * give it away. */
function Cover({ onReveal }: CoverProps) {
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-3 p-8 text-center">
      <EyeOff className="size-6 text-ink-faint" />
      <h2 className="font-semibold text-[15px]">Hidden while you play</h2>
      <p className="max-w-[44ch] text-[13px] text-ink-muted">
        The Spoiler Log shows where every item is. Reveal it if you're stuck, or
        when you're done.
      </p>
      <Button onClick={onReveal}>Reveal Spoiler Log</Button>
    </div>
  );
}
