import { ExternalLink, Info, LoaderCircle, X } from "lucide-react";
import { type ReactNode, useEffect } from "react";
import { commands } from "@/bindings";
import { Callout, InlineError } from "@/components/callout";
import { Help } from "@/components/help";
import { LoadGate } from "@/components/load-gate";
import { Page } from "@/components/page-header";
import { linkClass, noteClass } from "@/components/styles";
import { TipButton } from "@/components/tip-button";
import { Button } from "@/components/ui/button";
import { ItemsGrid } from "@/features/tracker";
import { call } from "@/lib/api";
import { useRequestState } from "@/lib/request";
import { cn } from "@/lib/utils";
import { load, useItems } from "@/stores/items";
import { openSettings } from "@/stores/shell";
import { useReadOnly } from "@/stores/tracked";
import { useUi } from "@/stores/ui";
import { Background } from "./background";
import { Hidden } from "./hidden";
import { Missing } from "./missing";
import { Size } from "./size";
import { Spacing } from "./spacing";
import { Titles } from "./titles";

/** The Items tab: the grid, its options and the Pop Out button. An agent's
 * run has the grid alone. */
export function Items() {
  const loaded = useItems((s) => s.loaded);
  const error = useItems((s) => s.error);

  useEffect(() => {
    if (!useItems.getState().loaded) void load();
  }, []);

  return (
    <LoadGate loaded={loaded} error={error}>
      <Page wide className="min-h-0 flex-1">
        <OwnIconsBanner />
        <Board />
      </Page>
    </LoadGate>
  );
}

const boxClass = "rounded-lg border border-line bg-surface p-4 shadow-xs";

/** The grid with its options beside it, or alone in an agent's run. */
function Board() {
  const readOnly = useReadOnly();

  if (readOnly)
    return (
      <>
        <LoadError />
        <Building />
        <div className={cn(boxClass, "min-h-0 flex-1 overflow-auto")}>
          <ItemsGrid />
        </div>
      </>
    );

  return (
    <div className="flex min-h-0 flex-1 gap-5">
      {/* Room above the top sections for their toolbars. */}
      <div className={cn(boxClass, "min-w-0 flex-1 overflow-auto pt-12")}>
        <ItemsGrid edit />
      </div>
      <aside
        className={cn(
          boxClass,
          "flex w-64 shrink-0 flex-col gap-5 overflow-auto",
        )}
      >
        <PopOutButton />
        <LoadError />
        <Building />
        <Setting title="Size">
          <Size />
        </Setting>
        <Background />
        <Missing />
        <Setting title="Layout">
          <p className={noteClass}>
            Hover a section to move, resize or hide it.
          </p>
          <Titles />
          <Spacing />
          <Hidden />
        </Setting>
      </aside>
    </div>
  );
}

/** Why the grid's last read failed, if it did. */
function LoadError() {
  const error = useItems((s) => s.error);

  return <InlineError error={error} />;
}

/** Says the tracker shows zootr-nx's own icons, and where to turn on the
 * game's. Hidden once dismissed, which `ui.json` keeps. */
function OwnIconsBanner() {
  const own = useItems((s) => s.art === "fallback");
  const [dismissed, setDismissed] = useUi.usePath("items.bannerDismissed");

  if (!own || dismissed) return null;

  return (
    <Callout
      tone="info"
      icon={Info}
      action={
        <div className="flex items-center gap-3">
          <button
            type="button"
            className={linkClass}
            onClick={() => openSettings("settings")}
          >
            Open Settings
          </button>
          <TipButton
            label="Dismiss"
            tip="Dismiss"
            variant="ghost"
            size="icon-sm"
            onClick={() => setDismissed(true)}
          >
            <X />
          </TipButton>
        </div>
      }
    >
      Showing zootr-nx's own icons. To draw the game's icons from your game
      dump, turn on game assets in Settings.
    </Callout>
  );
}

/** Opens the tracker in its own window, saying why if it can't. */
function PopOutButton() {
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center gap-2">
        <PopOut />
        <Help topic="items" />
      </div>
    </div>
  );
}

/** The Pop Out button. Keeps its own request, so it is the one that
 * draws while the request runs. */
function PopOut() {
  const popOut = useRequestState();

  return (
    <Button
      variant="secondary"
      className="flex-1"
      disabled={popOut.busy}
      onClick={() => popOut.run(() => call(commands.itemsPopOut(null)))}
    >
      <ExternalLink />
      Pop Out
    </Button>
  );
}

/** Says the icons are still being built from the dump. */
function Building() {
  const art = useItems((s) => s.art);

  if (art !== "building") return null;

  return (
    <Callout icon={LoaderCircle} className="[&>svg]:animate-spin">
      Building icons from your game dump. This happens once per dump.
    </Callout>
  );
}

/** Props for {@link Setting}. */
interface SettingProps {
  title: string;
  children: ReactNode;
}

/** A titled group of the side panel. */
function Setting({ title, children }: SettingProps) {
  return (
    <fieldset className="flex flex-col gap-2">
      <legend className="type-overline mb-2">{title}</legend>
      {children}
    </fieldset>
  );
}
