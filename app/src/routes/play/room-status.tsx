import type { ReactNode } from "react";
import type { Summary } from "@/bindings";
import { InlineError } from "@/components/callout";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { gameLost, reconnecting, refusal } from "@/routes/play/ap-lines";
import { DeathLinkBadge } from "@/routes/play/death-link-badge";
import { connect, disconnect, useAp } from "@/stores/ap";
import { useLive } from "@/stores/live";
import { useUi } from "@/stores/ui";

/** The room's dot: hollow while there's no connection. */
const DOT = {
  off: "shadow-[inset_0_0_0_1.5px_var(--ink-faint)]",
  wait: "animate-pulse bg-gold",
  on: "bg-primary",
  bad: "bg-danger",
} as const;

/** Props for {@link RoomStatus}. */
interface RoomStatusProps {
  /** The installed AP slot. */
  entry: Summary;
  /** Set up room, where the fields are. */
  onSetUp: () => void;
}

/** The room line, and under it why the last Connect couldn't start. The
 * header shows this too, so the error sits with the button that failed. */
export function RoomStatus(props: RoomStatusProps) {
  return (
    <>
      <RoomLine {...props} />
      <StartError />
    </>
  );
}

/** Why the last Connect couldn't start. Subscribes to the client's error. */
function StartError() {
  const error = useAp((s) => s.error);

  return <InlineError error={error ?? undefined} />;
}

/** One line saying whether the game is talking to its Archipelago room,
 * with the one step that fits. The bold word names the state, so the dot
 * is never alone. */
function RoomLine({ entry, onSetUp }: RoomStatusProps) {
  const status = useAp((s) => s.status);
  // Each line the client logs reaches only what it says: these read the
  // log in the selector and answer with a primitive, so a line that
  // changes nothing here leaves the room line as it was.
  const lost = useAp((s) => s.status === "connected" && gameLost(s.lines));
  const [server] = useUi.usePath(
    `ap.rooms.${entry.id}.server`,
    entry.ap_server ?? "",
  );

  const slot = entry.ap_slot ?? "";

  const refused = useAp((s) =>
    s.status === "refused" ? refusal(s.lines, slot) : "",
  );

  const addr = server && (
    <span className="font-mono text-[12.5px] text-ink-muted">{server}</span>
  );
  const go = () => void connect(entry);

  if (status === "connected") {
    return (
      <Strip
        dot={lost ? "wait" : "on"}
        action={<Act variant="ghost" label="Disconnect" onClick={disconnect} />}
      >
        <span>
          <b className="font-semibold">Connected</b> as {slot}
          {lost && ", but the game isn't answering"}
        </span>
        {addr}
        {entry.death_link && <DeathLinkBadge />}
      </Strip>
    );
  }

  if (status === "connecting") {
    return (
      <Strip
        dot="wait"
        action={<Act variant="ghost" label="Cancel" onClick={disconnect} />}
      >
        <Connecting />
        {addr}
      </Strip>
    );
  }

  if (status === "refused") {
    return (
      <Strip dot="bad" action={<Act label="Try Again" onClick={go} />}>
        <span>
          <b className="font-semibold">Refused:</b> {refused}
        </span>
      </Strip>
    );
  }

  if (!server) {
    return (
      <Strip dot="off" action={<Act label="Set Up Room" onClick={onSetUp} />}>
        <b className="font-semibold">No room yet</b>
        <span className="text-ink-muted">
          Add the server in the Archipelago tab
        </span>
      </Strip>
    );
  }

  return (
    <Strip dot="off" action={<ConnectAct onClick={go} />}>
      <b className="font-semibold">Not connected</b>
      {addr}
      <StartFirst />
    </Strip>
  );
}

/** The Connect action, held off until the game runs: the client reaches
 * the room through it. Subscribes to the game's state. */
function ConnectAct({ onClick }: { onClick: () => void }) {
  const playing = useLive((s) => s.status.state !== "Waiting");

  return (
    <Act
      variant="default"
      label="Connect"
      onClick={onClick}
      disabled={!playing}
    />
  );
}

/** Says to start the game first, while it isn't running. Subscribes to the
 * game's state. */
function StartFirst() {
  const playing = useLive((s) => s.status.state !== "Waiting");

  if (playing) return null;

  return <span className="text-ink-muted">Start the game first</span>;
}

/** The word for a client still reaching the room. Each line the client logs
 * reaches it as a primitive, so one that changes nothing here leaves it as
 * it was. */
function Connecting() {
  const retrying = useAp(
    (s) => s.status === "connecting" && reconnecting(s.lines),
  );

  return (
    <b className="font-semibold">{retrying ? "Reconnecting" : "Connecting"}</b>
  );
}

/** Props for {@link Strip}. */
interface StripProps {
  /** The room's state. A live connection's dot pings, and a refusal sits
   * on a danger ground. */
  dot: keyof typeof DOT;
  action: ReactNode;
  children: ReactNode;
}

/** The room line's sunken strip: dot, words, then its action. */
function Strip({ dot, action, children }: StripProps) {
  return (
    <div
      role="status"
      className={cn(
        "flex items-center gap-3 rounded-md py-2 pr-2 pl-3 text-[13px]",
        dot === "bad" ? "bg-danger-soft text-danger-ink" : "bg-surface-sunken",
      )}
    >
      <span className="relative flex size-[7px] shrink-0">
        {dot === "on" && (
          <span className="absolute inset-0 animate-ping rounded-full bg-primary opacity-60" />
        )}
        <span className={cn("relative size-[7px] rounded-full", DOT[dot])} />
      </span>
      <span className="flex min-w-0 flex-1 flex-wrap items-center gap-2">
        {children}
      </span>
      {action}
    </div>
  );
}

/** Props for {@link Act}. */
interface ActProps {
  label: string;
  onClick: () => void;
  variant?: "default" | "ghost" | "secondary";
  disabled?: boolean;
}

/** The room line's one action. */
function Act({ label, onClick, variant = "secondary", disabled }: ActProps) {
  return (
    <Button size="sm" variant={variant} onClick={onClick} disabled={disabled}>
      {label}
    </Button>
  );
}
