import { Eye, EyeOff, Navigation, RefreshCw, X } from "lucide-react";
import { memo, useMemo } from "react";
import type { DevNear } from "@/bindings";
import { GhostButton, GhostIconButton } from "@/components/buttons/ghost";
import { SearchInput } from "@/components/search-input";
import { Tip } from "@/components/tip";
import { SwitchField } from "@/components/toggle-field";
import { Segmented } from "@/components/ui/segmented";
import { Ago } from "@/dev/activity";
import { DevCard, GroupHead } from "@/dev/dev-card";
import { ActorText, ListNote, MapActors, MapGate } from "@/dev/map-actors";
import { warpBeside } from "@/dev/requests";
import { sortRows } from "@/dev/sort";
import { SortToggle } from "@/dev/sort-toggle";
import { StarRow } from "@/dev/star-button";
import { useStar, useStars } from "@/dev/stars";
import { HOVER_ACTION, LIST, ROW } from "@/dev/styles";
import {
  type HiddenChip,
  type LiveRow,
  named,
  readLive,
  showAll,
  showOne,
  toggle,
  useActorMapLabel,
  useHiddenChips,
  useLiveReads,
  useLiveRows,
} from "@/dev/use-live-actors";
import { cn } from "@/lib/utils";
import { send, useCanSend, useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** Actors' tabs. */
const TABS: { id: "nearby" | "all"; label: string }[] = [
  { id: "nearby", label: "Nearby" },
  { id: "all", label: "All in Map" },
];

/** The live actors nearest Link, each one's model hidden or shown with a
 * click, or every placement of the map, each a warp away. */
export function ActorsTab() {
  const [tab, setTab] = useUi.usePath("dev.actors.tab");
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2.5">
      <Segmented
        aria-label="Actors"
        full
        options={TABS}
        value={tab}
        onValueChange={setTab}
      />
      <MapGate>
        {tab === "nearby" ? <Nearby /> : <MapActors list="all" />}
      </MapGate>
    </div>
  );
}

/** Keeps the live list read, and the hidden actors hidden after each
 * load, whichever tab is open. Shows nothing. */
export function LiveReads() {
  useLiveReads();
  return null;
}

function Nearby() {
  return (
    <>
      <HiddenCard />
      <div className="flex items-center gap-2">
        <LiveSearchInput />
        <SortToggle list="nearby" />
        <LiveFollowSwitch />
      </div>
      <LiveList />
    </>
  );
}

/** The actors hidden so far, each shown again with its ×, or all at once. */
function HiddenCard() {
  const chips = useHiddenChips();

  if (chips.length === 0) return null;

  return (
    <DevCard title="Hidden" meta="hidden again after each load">
      <ul aria-label="Hidden actors" className="flex flex-wrap gap-1.5">
        {chips.map((chip) => (
          <li key={chip.hidden.hash}>
            <Chip {...chip} />
          </li>
        ))}
      </ul>
      <div className="mt-1.5 flex justify-end">
        <ShowAllButton />
      </div>
    </DevCard>
  );
}

function ShowAllButton() {
  const can = useCanSend();

  return (
    <GhostButton
      disabled={!can}
      onClick={() => send("hide", "show every hidden actor", showAll)}
    >
      Show All
    </GhostButton>
  );
}

/** One hidden actor, dimmed while it isn't hidden in the game now. */
function Chip({ hidden, tag, live }: HiddenChip) {
  const name = named(hidden.actor, tag);

  return (
    <span
      className={cn(
        "inline-flex items-center gap-0.5 rounded-sm bg-surface-sunken py-0.5 pl-2 text-[12px]",
        !live && "opacity-50",
      )}
    >
      {hidden.actor}
      {tag && <span className="text-ink-faint">{tag}</span>}
      <ChipButton
        name={name}
        onClick={() => send("hide", `show ${name}`, () => showOne(hidden, tag))}
      />
    </span>
  );
}

function ChipButton({ name, onClick }: { name: string; onClick: () => void }) {
  const can = useCanSend();

  return (
    <GhostIconButton title={`Show ${name}`} disabled={!can} onClick={onClick}>
      <X />
    </GhostIconButton>
  );
}

function LiveSearchInput() {
  const [query, setQuery] = useDev.usePath("live.query");

  return (
    <SearchInput
      label="Search live actors"
      placeholder="Search nearby actors"
      boxClassName="flex-1"
      value={query}
      onChange={setQuery}
    />
  );
}

function LiveFollowSwitch() {
  const [follow, setFollow] = useDev.usePath("live.follow");

  return (
    <SwitchField
      id="live-follow"
      label="Follow"
      labelClassName="text-xs"
      checked={follow}
      onChange={setFollow}
    />
  );
}

/** The starred live actors, then every one matching the search, in the
 * picked order at the last read. Or why there are none to show. */
function LiveList() {
  const live = useLiveRows();
  const label = useActorMapLabel("Live actors");
  const sort = useUi((s) => s.dev.sort.nearby);
  const rows = useMemo(
    () =>
      live.status === "ok"
        ? sortRows(live.rows, sort, (r) => ({
            name: r.near.actor,
            tag: r.tag,
            distance: r.near.distance ?? undefined,
          }))
        : [],
    [live, sort],
  );

  return (
    <div className={cn(LIST, "min-h-0 flex-1 pb-1")}>
      <div className="sticky top-0 z-1 flex items-center bg-surface pr-1">
        <div className="min-w-0 flex-1">
          <GroupHead
            title={sort === "near" ? "Nearest First" : "A–Z"}
            count={
              live.status === "ok" ? (
                <span className="normal-case tracking-normal">
                  read <ReadAgo />
                </span>
              ) : undefined
            }
          />
        </div>
        <LiveButton />
      </div>
      {live.status === "ok" && <StarredRows map={live.map} rows={rows} />}
      <ul aria-label={label}>
        {live.status === "ok" ? (
          <LiveRows rows={rows} map={live.map} />
        ) : (
          <ListNote>
            {live.status === "error" ? live.error : "Reading the actors…"}
          </ListNote>
        )}
      </ul>
    </div>
  );
}

function StarredRows({ map, rows }: { map: string; rows: LiveRow[] }) {
  const { list } = useStars("actors");

  const starred = useMemo(
    () => rows.filter((r) => list.includes(r.near.hash)),
    [rows, list],
  );

  if (starred.length === 0) return null;

  return (
    <>
      <GroupHead title="Starred" count={starred.length} />
      <ul aria-label="Starred live actors">
        <LiveRows rows={starred} map={map} />
      </ul>
    </>
  );
}

function LiveButton() {
  const disabled = useDev((s) => !s.ready);

  return (
    <GhostIconButton
      title="Refresh"
      disabled={disabled}
      onClick={() => void readLive()}
    >
      <RefreshCw />
    </GhostIconButton>
  );
}

/** How long ago the last read came. */
function ReadAgo() {
  const at = useDev((s) => s.live.at);
  return <Ago at={at} />;
}

function LiveRows({ rows, map }: { rows: LiveRow[]; map: string }) {
  if (rows.length === 0) return <ListNote>No actors match</ListNote>;

  return rows.map((row) => (
    <li key={row.near.hash}>
      {row.near.hidden === "game" ? (
        <GameHidden row={row} />
      ) : (
        <LiveActor row={row} map={map} />
      )}
    </li>
  ));
}

/** A live row's name, tag and distance, after its leading mark. */
function RowText({
  row: { near, tag },
  note,
  struck,
}: {
  row: LiveRow;
  note?: string;
  struck?: boolean;
}) {
  return (
    <ActorText
      actor={near.actor}
      check={near.check}
      tag={tag}
      note={note ?? `${near.distance?.toFixed(1) ?? "?"} m`}
      struck={struck}
    />
  );
}

/** Props for {@link LiveActor}. */
interface LiveActorProps {
  row: LiveRow;
  map: string;
}

/** Whether two draws of a live actor read the same. Each read makes its
 * rows afresh, but keeps each actor that didn't change. */
const sameActor = (a: LiveActorProps, b: LiveActorProps) =>
  a.row.near === b.row.near && a.row.tag === b.row.tag && a.map === b.map;

/** A live actor: a click hides its model or shows it again, and Warp
 * beside, on hover, takes Link to it on the side picked in Warp. Memoized,
 * so a read that didn't change it skips its redraw. */
const LiveActor = memo(function LiveActor({ row, map }: LiveActorProps) {
  const hidden = row.near.hidden === "ours";
  const { actor, hash } = row.near;
  const name = named(actor, row.tag);
  const star = useStar("actors", hash);

  return (
    <StarRow
      star={{ name, on: star.on, onToggle: star.toggle }}
      aria-pressed={hidden}
      onClick={() =>
        send("hide", `${hidden ? "show" : "hide"} ${name}`, () =>
          toggle(row.near, map, row.tag),
        )
      }
      className={cn(hidden && "text-ink-muted")}
      actions={<WarpButton name={name} {...row.near} />}
    >
      {hidden ? <EyeOff aria-hidden /> : <Eye aria-hidden />}
      <RowText row={row} struck={hidden} />
    </StarRow>
  );
}, sameActor);

interface WarpButtonProps extends Pick<DevNear, "actor" | "hash"> {
  name: string;
}

function WarpButton({ actor, hash, name }: WarpButtonProps) {
  const can = useCanSend();

  return (
    <Tip tip="Warp beside">
      <button
        type="button"
        aria-label={`Warp beside ${name}`}
        disabled={!can}
        onClick={() => void warpBeside(actor, hash)}
        className={cn(HOVER_ACTION, "text-ink-muted")}
      >
        <Navigation />
      </button>
    </Tip>
  );
}

/** An actor the game keeps hidden: shown, not toggled, since a show never
 * undoes the game's own hide. */
function GameHidden({ row }: { row: LiveRow }) {
  return (
    <div className={cn(ROW, "py-1 pl-3 text-ink-faint")}>
      <EyeOff aria-hidden className="mr-1 opacity-50" />
      <RowText row={row} note="hidden by game" />
    </div>
  );
}
