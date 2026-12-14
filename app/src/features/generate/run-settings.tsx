import { Heart } from "lucide-react";
import type { RunRow } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { BuildOverview } from "@/features/generate/build-overview";
import { GenerateSteps } from "@/features/generate/generate-steps";
import { useRunSource } from "@/features/generate/run-source";
import { SaveFavorite } from "@/features/generate/save-favorite";
import type { Source } from "@/lib/drift";
import { useScope } from "@/lib/scope";
import { useConfig } from "@/stores/config";
import { takeDraft } from "@/stores/seeds";

/** A run before its start: its Settings section, where they came from and
 * how many are on, a favorite to load or save, then what it builds with. */
export function RunSettings({ row }: { row: RunRow }) {
  return (
    <section aria-label="Settings" className="flex flex-col gap-3">
      <GenerateSteps done={false} run={row.run.id} />
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="font-semibold text-[15px] leading-[22px]">Settings</h2>
        <SettingsSource />
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <GhostButton>
              <Heart />
              Load a favorite
            </GhostButton>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="w-[260px]">
            <FavoriteItems />
          </DropdownMenuContent>
        </DropdownMenu>
        <SaveFavorite />
      </div>
      <BuildOverview row={row} />
    </section>
  );
}

/** Where the run's settings came from and how many are on. Subscribes to
 * the run's source. */
function SettingsSource() {
  const { from, on } = useRunSource();

  return (
    <p className="mr-auto text-[13px] text-ink-faint">
      From {from} · <b className="font-medium text-ink-muted">{on} on</b>
    </p>
  );
}

/** The favorites and built-ins a click loads into the run. Subscribes to
 * both lists. */
function FavoriteItems() {
  const mine = useConfig((s) => s.config.favorites);
  const builtIns = useConfig((s) => s.builtIns);

  const scope = useScope();

  const load = (source: Source) => void takeDraft(scope, source);

  return (
    <>
      {mine.length === 0 && (
        <DropdownMenuItem disabled>None saved yet</DropdownMenuItem>
      )}
      {mine.map((f) => (
        <DropdownMenuItem key={f.name} onSelect={() => load(f)}>
          {f.name}
        </DropdownMenuItem>
      ))}
      {builtIns.length > 0 && (
        <>
          <DropdownMenuSeparator />
          <DropdownMenuLabel>Built in</DropdownMenuLabel>
          {builtIns.map((b) => (
            <DropdownMenuItem key={b.id} onSelect={() => load(b)}>
              {b.name}
            </DropdownMenuItem>
          ))}
        </>
      )}
    </>
  );
}
