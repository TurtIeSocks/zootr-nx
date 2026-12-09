import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { ChevronUp, Wrench } from "lucide-react";
import { useEffect, useState } from "react";
import type { Status } from "@/bindings";
import { TipButton } from "@/components/tip-button";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { cn } from "@/lib/utils";
import { Ping } from "@/shell/status-pill";
import { useDevTools } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";
import { openDev, openSettings } from "@/stores/shell";
import { UpdateAlert } from "@/update/update-alert";
import { Version } from "@/update/version";

/** What keeps the game from playing, one phrase each. */
function problems({ game, targets }: Status): string[] {
  return [
    ...(game ? [] : ["Game dump missing"]),
    ...(targets.length === 0 ? ["No target yet"] : []),
    ...targets.filter((t) => !t.app).map((t) => `${t.name} missing`),
  ];
}

/** A status dot: the primary when found, red when missing, with a ping
 * while a game runs. */
function Dot({ found, running }: { found: boolean; running?: boolean }) {
  return (
    <span
      aria-hidden
      className={cn(
        "relative size-[7px] shrink-0 rounded-full",
        found ? "bg-primary" : "bg-danger",
      )}
    >
      {found && running && (
        <Ping className="-inset-[3px] animate-ping-soft bg-primary" />
      )}
    </span>
  );
}

/** Props for {@link Part}. */
interface PartProps {
  found: boolean;
  running?: boolean;
  /** The Settings page that fixes it. */
  page: string;
  onOpen: () => void;
  children: string;
}

/** One line of the popover: the game dump or a target, opening its page. */
function Part({ found, running, page, onOpen, children }: PartProps) {
  return (
    <button
      type="button"
      onClick={() => {
        openSettings(page);
        onOpen();
      }}
      className="flex h-[30px] w-full cursor-pointer items-center gap-2 rounded-sm px-2 text-left text-[13px] transition-colors duration-(--duration-fast) ease-out hover:bg-surface-hover"
    >
      <Dot found={found} running={running} />
      {children}
      {!found && <span className="text-danger-ink"> missing</span>}
      {running && <span className="text-ink-faint"> running</span>}
    </button>
  );
}

/** The game dump and the targets in one row: ready to play, or the problem
 * named in red. Its popover lists each. */
function StatusRow() {
  const [status] = useSeeds.usePath("status");
  const [open, setOpen] = useState(false);
  const bad = problems(status);
  const n = status.targets.length;
  const running = status.targets.some((t) => t.running);
  const close = () => setOpen(false);
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <button
          type="button"
          className={cn(
            "flex h-8 w-full cursor-pointer items-center gap-2 rounded-md border border-line bg-surface px-2 text-left text-[12.5px] text-ink transition-colors duration-(--duration-fast) ease-out hover:bg-surface-hover",
            bad.length > 0 &&
              "border-transparent bg-danger-soft text-danger-ink hover:bg-danger-soft",
          )}
        >
          <Dot found={bad.length === 0} running={running} />
          <span className="min-w-0 truncate">
            {bad.length === 0
              ? "Ready to play"
              : bad.length === 1
                ? bad[0]
                : `${bad.length} problems`}
          </span>
          <span className="ml-auto shrink-0 text-ink-faint text-xs">
            {n} {n === 1 ? "target" : "targets"}
          </span>
          <ChevronUp aria-hidden className="size-3.5 shrink-0 text-ink-faint" />
        </button>
      </PopoverTrigger>
      <PopoverContent side="right" align="end" className="w-60 p-1">
        <Part found={status.game} page="settings" onOpen={close}>
          Game dump
        </Part>
        {status.targets.map((t) => (
          <Part
            key={t.name}
            found={t.app}
            running={t.running}
            page="targets"
            onOpen={close}
          >
            {t.name}
          </Part>
        ))}
      </PopoverContent>
    </Popover>
  );
}

/** How often to ask whether the dev window is open. */
const POLL_MS = 1000;

/** Whether the dev panel's window is open, which only it can close. */
function useDevOpen() {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    const ask = () =>
      WebviewWindow.getByLabel("dev").then(
        (w) => setOpen(w !== null),
        () => setOpen(false),
      );
    void ask();
    const timer = setInterval(() => void ask(), POLL_MS);
    return () => clearInterval(timer);
  }, []);
  return open;
}

/** Opens the dev panel, tinted while its window is open. */
function DevToggle() {
  const open = useDevOpen();
  return (
    <TipButton
      label="Dev panel"
      variant="ghost"
      tip={open ? "Dev panel: open" : "Dev panel"}
      pressed={open}
      className="aria-pressed:bg-primary-soft aria-pressed:text-primary-ink"
      onClick={openDev}
    >
      <Wrench />
    </TipButton>
  );
}

/** The sidebar's foot: the update line when one is ready, the status row,
 * then the version, and the dev panel toggle with Developer Tools on. */
export function SidebarFoot() {
  const devTools = useDevTools();
  return (
    <div className="flex shrink-0 flex-col gap-2 border-line border-t p-3">
      <UpdateAlert />
      <StatusRow />
      <div className="flex items-center gap-1.5">
        <Version />
        {devTools && <DevToggle />}
      </div>
    </div>
  );
}
