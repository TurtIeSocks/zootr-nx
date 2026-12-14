import { type Ref, useEffect, useId, useRef } from "react";
import type { RunRow, Summary } from "@/bindings";
import { CardHeader } from "@/components/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ApLog } from "@/routes/play/ap-log";
import { DeathLinkBadge } from "@/routes/play/death-link-badge";
import { RevealPassword } from "@/routes/play/reveal-password";
import { RoomStatus } from "@/routes/play/room-status";
import { roomIn, useAp } from "@/stores/ap";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** The room of a started Archipelago run, and the client's log. */
export function RoomCard({ row }: { row: RunRow }) {
  const { seed } = row;

  return (
    <>
      <section className="rounded-lg border border-line bg-surface shadow-xs">
        <CardHeader
          title="Room"
          help="ap-room"
          description={
            seed
              ? `Where ${seed.ap_slot} plays. Kept with this seed.`
              : undefined
          }
          action={seed?.death_link && <DeathLinkBadge />}
        />
        <div className="flex flex-col gap-3 px-4 pb-4">
          {seed ? (
            <Room entry={seed} />
          ) : (
            <p className="text-[13px] text-ink-muted">
              This run's seed is gone from History, so it has no room.
            </p>
          )}
        </div>
      </section>
      <ApLog />
    </>
  );
}

/** Keeps `part` of the room for `entry`, with the rest as it is. */
const keep = (entry: Summary, part: { server?: string; password?: string }) =>
  useUi.setPath(`ap.rooms.${entry.id}`, {
    ...roomIn(useUi.getState().ap.rooms, entry),
    ...part,
  });

/** Whether the client is connecting or connected, which locks the fields. */
const lockedNow = (s: ReturnType<typeof useAp.getState>) =>
  s.status === "connecting" || s.status === "connected";

/** The room's server and password, kept with the seed, and its status.
 * Both lock while the client is connecting or connected. */
function Room({ entry }: { entry: Summary }) {
  const server = useRef<HTMLInputElement>(null);
  const id = useId();

  return (
    <>
      <div className="grid grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)] gap-3">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${id}-server`}>Server</Label>
          <ServerInput entry={entry} id={`${id}-server`} inputRef={server} />
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${id}-password`}>Password</Label>
          <PasswordBox entry={entry} id={`${id}-password`} />
        </div>
      </div>
      <RoomStatus entry={entry} onSetUp={() => server.current?.focus()} />
    </>
  );
}

/** Props for the room's fields. */
interface FieldProps {
  entry: Summary;
  id: string;
}

/** The server field. Subscribes to the server kept and to the lock. */
function ServerInput({
  entry,
  id,
  inputRef,
}: FieldProps & { inputRef: Ref<HTMLInputElement> }) {
  const locked = useAp(lockedNow);
  const server = useUi((s) => roomIn(s.ap.rooms, entry).server);

  return (
    <Input
      ref={inputRef}
      id={id}
      className="h-8 font-mono"
      placeholder="archipelago.gg:38281"
      value={server}
      disabled={locked}
      onChange={(e) => keep(entry, { server: e.target.value })}
    />
  );
}

/** The password field and the button that shows or hides it. The password
 * hides again as the box goes. */
function PasswordBox({ entry, id }: FieldProps) {
  useEffect(
    () => () => useShell.setPath("play.play.passwordShown", undefined),
    [],
  );

  return (
    <div className="relative">
      <PasswordInput entry={entry} id={id} />
      <RevealPassword />
    </div>
  );
}

/** The password field. Subscribes to the password kept, whether it shows and
 * the lock. */
function PasswordInput({ entry, id }: FieldProps) {
  const locked = useAp(lockedNow);
  const password = useUi((s) => roomIn(s.ap.rooms, entry).password);
  const shown = useShell((s) => s.play?.play?.passwordShown ?? false);

  return (
    <Input
      id={id}
      clearable={false}
      className="h-8 pr-9"
      type={shown ? "text" : "password"}
      placeholder="None"
      value={password}
      disabled={locked}
      onChange={(e) => keep(entry, { password: e.target.value })}
    />
  );
}
