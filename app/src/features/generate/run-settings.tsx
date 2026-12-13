import { BookmarkPlus, Heart } from "lucide-react";
import { useState } from "react";
import type { RunRow } from "@/bindings";
import { Button } from "@/components/ui/button";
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
import { NameDialog } from "@/features/generate/label-dialog";
import { useRunSource } from "@/features/generate/run-source";
import type { Source } from "@/lib/drift";
import { useScope } from "@/lib/scope";
import { useConfig } from "@/stores/config";
import { saveFavorite } from "@/stores/favorites";
import { takeDraft } from "@/stores/seeds";

/** A run before its start: its Settings section, where they came from and
 * how many are on, a favorite to load or save, then what it builds with. */
export function RunSettings({ row }: { row: RunRow }) {
  const { from, on } = useRunSource();
  return (
    <section aria-label="Settings" className="flex flex-col gap-3">
      <GenerateSteps done={false} run={row.run.id} />
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="font-semibold text-[15px] leading-[22px]">Settings</h2>
        <p className="mr-auto text-[13px] text-ink-faint">
          From {from} · <b className="font-medium text-ink-muted">{on} on</b>
        </p>
        <LoadFavorite />
        <SaveFavorite />
      </div>
      <BuildOverview row={row} />
    </section>
  );
}

/** Loads a favorite or a built-in into the run. */
function LoadFavorite() {
  const mine = useConfig((s) => s.config.favorites);
  const builtIns = useConfig((s) => s.builtIns);
  const scope = useScope();
  const load = (source: Source) => void takeDraft(scope, source);
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="ghost" size="sm">
          <Heart />
          Load a favorite
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-[260px]">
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
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** Saves the run's settings, pins, colors and music as a favorite. */
export function SaveFavorite() {
  const [naming, setNaming] = useState(false);
  return (
    <>
      <Button variant="ghost" size="sm" onClick={() => setNaming(true)}>
        <BookmarkPlus />
        Save as favorite
      </Button>
      <FavoriteDialog open={naming} onClose={() => setNaming(false)} />
    </>
  );
}

/** Names the run's settings as a new favorite. */
export function FavoriteDialog({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}) {
  return (
    <NameDialog
      open={open}
      onClose={onClose}
      heading="Save as favorite"
      description="Keeps this playthrough's settings, pins, colors and music under a name"
      formKey=""
      label={undefined}
      onSave={async (l) => {
        await saveFavorite(l);
      }}
    />
  );
}
