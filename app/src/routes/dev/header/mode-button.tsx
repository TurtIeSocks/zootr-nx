import { Check, PanelTop } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { Separator } from "@/components/ui/separator";
import {
  type ModeItem,
  modeItems,
  openModeMenu,
  padDriven,
  useBar,
} from "@/features/window-frame";
import { cn } from "@/lib/utils";

/** The window's mode: a window, floating over the game, or docked to it.
 * Hidden while the bar shows, since the bar has the same button. The
 * system menu by pointer, the same picks as a list by controller, which
 * can't drive a system menu. */
export function ModeButton() {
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

/** The mode menu as a list in the page, for the controller, which can't
 * drive the system menu: the same picks, each submenu a heading over its
 * own. A pick closes it with `close`. */
function ModeList({ close }: { close: () => void }) {
  const [items, setItems] = useState<ModeItem[]>();

  useEffect(() => {
    let live = true;
    void modeItems().then((i) => live && setItems(i));
    return () => {
      live = false;
    };
  }, []);

  if (!items) return null;

  return (
    <div
      role="menu"
      aria-label="Window mode"
      className="flex max-h-[70vh] flex-col overflow-auto"
    >
      {rows(items, 0, close)}
    </div>
  );
}

function rows(
  items: ModeItem[],
  depth: number,
  close: () => void,
): ReactNode[] {
  const pad = { paddingLeft: `${0.5 + depth * 0.75}rem` };
  return items.map((it, i) => {
    if (!("text" in it)) {
      const before = items[i - 1];
      const key = `after ${before && "text" in before ? before.text : ""}`;
      return <Separator key={key} className="my-1" />;
    }
    if (it.items)
      return (
        <div key={it.text}>
          <p style={pad} className="py-1 text-ink-muted text-xs">
            {it.text}
          </p>
          {rows(it.items, depth + 1, close)}
        </div>
      );
    if (!it.action)
      return (
        <p key={it.text} style={pad} className="py-1 text-ink-muted text-xs">
          {it.text}
        </p>
      );
    const { action } = it;
    return (
      <button
        key={it.text}
        type="button"
        {...(it.checked === undefined
          ? { role: "menuitem" }
          : { role: "menuitemcheckbox", "aria-checked": it.checked })}
        disabled={it.enabled === false}
        style={pad}
        onClick={() => {
          action();
          close();
        }}
        className="flex items-center gap-2 rounded py-1 pr-2 text-left text-sm hover:bg-surface-hover disabled:opacity-50"
      >
        <Check
          aria-hidden
          className={cn("size-3.5 shrink-0", !it.checked && "invisible")}
        />
        {it.text}
      </button>
    );
  });
}
