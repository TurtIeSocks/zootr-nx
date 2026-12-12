import { LoaderCircle, Moon, PanelTop, Search, Sun } from "lucide-react";
import { useState } from "react";
import { commands } from "@/bindings";
import { Tip } from "@/components/tip";
import { TipButton } from "@/components/tip-button";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { Segmented } from "@/components/ui/segmented";
import { ageOf, area } from "@/dev/areas";
import { InfinitySwitches } from "@/dev/infinity-switches";
import { openPalette } from "@/dev/nav";
import { call } from "@/lib/api";
import { hhmm, isDay } from "@/lib/clock";
import { cn } from "@/lib/utils";
import { ModeList } from "@/pop-out/mode-list";
import { openModeMenu } from "@/pop-out/mode-menu";
import { useBar } from "@/pop-out/overlay";
import { padDriven } from "@/pop-out/pad";
import { send, useCanSend, useDev } from "@/stores/dev";

/** The window's head, always on screen: where Link is, his age, the
 * search and the window mode, and the infinite switches. */
export function Header() {
  return (
    <header className="flex flex-col gap-3 bg-surface p-4 pb-3">
      <div className="flex items-start gap-2">
        <Where />
        <AgePicker />
        <TimeChip />
        <TipButton
          label="Find anything"
          tip="⌘K"
          variant="ghost"
          onClick={openPalette}
        >
          <Search />
        </TipButton>
        <ModeButton />
      </div>
      <InfinitySwitches />
    </header>
  );
}

/** Whether the game is read: filled and pinging while it is, hollow when
 * it isn't. */
function Dot({ on }: { on: boolean }) {
  return (
    <span aria-hidden className="relative flex size-2 shrink-0">
      {on && (
        <span className="absolute inline-flex size-full animate-ping rounded-full bg-primary opacity-50" />
      )}
      <span
        className={cn(
          "relative inline-flex size-2 rounded-full",
          on ? "bg-primary" : "border-[1.5px] border-ink-faint",
        )}
      />
    </span>
  );
}

/** Where Link is: the last warp's spot while he's still on its map, else
 * the area, then the area and map id, and what holds the game up. Or why
 * the game can't be read. */
function Where() {
  const [map] = useDev.usePath("game.state.map");
  const [loading] = useDev.usePath("game.state.loading");
  const [event] = useDev.usePath("game.state.event");
  const [error] = useDev.usePath("game.error");
  const [warp] = useDev.usePath("lastWarp");
  const title = "flex items-center gap-2 font-semibold text-[15px] leading-5";

  if (map === undefined)
    return (
      <div className="min-w-0 flex-1">
        <Tip focusable tip={error}>
          <p className={title}>
            <Dot on={false} />
            {error ? "Game not running" : "Looking for the game"}
          </p>
        </Tip>
        <p className="type-mono mt-0.5 text-ink-faint text-xs">—</p>
      </div>
    );
  const name = area(map);
  return (
    <div className="min-w-0 flex-1">
      <p className={title}>
        <Dot on />
        <span className="truncate">{warp?.map === map ? warp.spot : name}</span>
      </p>
      <p className="mt-0.5 flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[12.5px] text-ink-faint">
        <span>{name}</span>
        <span aria-hidden>·</span>
        <span className="type-mono">{map}</span>
        {loading ? (
          <Badge variant="gold">
            <LoaderCircle className="animate-spin" />
            Loading
          </Badge>
        ) : (
          event && <Badge variant="gold">Event Playing</Badge>
        )}
      </p>
    </div>
  );
}

const AGES = [
  { id: "child", label: "Child" },
  { id: "adult", label: "Adult" },
] as const;

/** Link's age as the game says it. Picking the other one swaps it. */
function AgePicker() {
  const [child] = useDev.usePath("game.state.child");
  const can = useCanSend();
  const age = ageOf(child);

  return (
    <Segmented
      aria-label="Age"
      options={AGES}
      value={age}
      disabled={!can || age === undefined}
      onValueChange={(id) => {
        if (id === age) return;
        void send("age", `switch to ${id}`, () => call(commands.devAge()));
      }}
    />
  );
}

const HOURS = Array.from({ length: 24 }, (_, hour) => hour);

/** What the game's clock reads, and the 24 hours to set it to. Gone with no
 * game to read. */
function TimeChip() {
  const [clock] = useDev.usePath("clock");
  const can = useCanSend();
  if (!clock) return null;
  return (
    <Popover>
      <Tip tip="Set the clock">
        <PopoverTrigger asChild>
          <Button
            size="sm"
            variant="secondary"
            disabled={!can}
            className="type-mono gap-1.5"
          >
            {isDay(clock.hour) ? (
              <Sun aria-hidden className="size-4 shrink-0" />
            ) : (
              <Moon aria-hidden className="size-4 shrink-0" />
            )}
            {hhmm(clock)}
          </Button>
        </PopoverTrigger>
      </Tip>
      <PopoverContent className="w-auto" align="end">
        <div className="grid grid-cols-6 gap-1">
          {HOURS.map((hour) => (
            <Button
              key={hour}
              size="sm"
              variant={hour === clock.hour ? "selected" : "ghost"}
              className="type-mono"
              onClick={() =>
                void send(
                  "time",
                  `set the clock to ${hhmm({ hour, minute: 0 })}`,
                  () => call(commands.devTime(hour)),
                )
              }
            >
              {hhmm({ hour, minute: 0 })}
            </Button>
          ))}
        </div>
      </PopoverContent>
    </Popover>
  );
}

/** The window's mode: a window, floating over the game, or docked to it.
 * Hidden while the bar shows, since the bar has the same button. The
 * system menu by pointer, the same picks as a list by controller, which
 * can't drive a system menu. */
function ModeButton() {
  const [open, setOpen] = useState(false);
  if (useBar()) return null;
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="Window mode"
          onClick={(e) => {
            if (padDriven()) return;
            e.preventDefault();
            void openModeMenu();
          }}
        >
          <PanelTop />
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="w-60 p-1">
        <ModeList close={() => setOpen(false)} />
      </PopoverContent>
    </Popover>
  );
}
