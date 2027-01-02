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
import { PreviewLine } from "@/features/generate/preview-line";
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
      <PreviewLine />
      <BuildOverview row={row} spot="settings" />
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

/** Loads `source` into the run. */
function useLoad() {
  const scope = useScope();

  return (source: Source) => void takeDraft(scope, source);
}

/** The favorites and built-ins a click loads into the run. */
function FavoriteItems() {
  const mine = useConfig((s) => s.config.favorites);

  const load = useLoad();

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
      <BuiltInItems />
    </>
  );
}

/** The built-in sources, under a label of their own. Absent while there
 * are none. Subscribes to the list. */
function BuiltInItems() {
  const builtIns = useConfig((s) => s.builtIns);

  const load = useLoad();

  if (builtIns.length === 0) return null;

  return (
    <>
      <DropdownMenuSeparator />
      <DropdownMenuLabel>Built in</DropdownMenuLabel>
      {builtIns.map((b) => (
        <DropdownMenuItem key={b.id} onSelect={() => load(b)}>
          {b.name}
        </DropdownMenuItem>
      ))}
    </>
  );
}
