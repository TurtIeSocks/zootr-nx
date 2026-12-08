import { PanelRightClose, PanelRightOpen } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  commands,
  type MapState,
  type PlandoCheck,
  type PlandoOptions,
  type Row,
  type Spot,
} from "@/bindings";
import { LoadGate } from "@/components/load-gate";
import { Button } from "@/components/ui/button";
import { call } from "@/lib/api";
import { count } from "@/lib/format";
import {
  itemLabels,
  type Plando,
  place,
  plandoRows,
  unplace,
} from "@/lib/plando";
import { useRequest } from "@/lib/request";
import { useLoad } from "@/lib/use-load";
import { cn } from "@/lib/utils";
import { known } from "@/map/levels";
import { MapCard, type MapCardProps } from "@/map/map-card";
import { MapView } from "@/map/map-view";
import { createPanel, PanelContext } from "@/map/panel-store";
import { useCard } from "@/map/use-card";
import { ItemDrawer } from "@/settings/plando-drawer";
import { ItemField } from "@/settings/plando-item-field";
import { NeedsSetting } from "@/settings/plando-parts";
import { useSaveConfig } from "@/settings/use-save-config";
import { init, useMap } from "@/stores/map";
import { useUi } from "@/stores/ui";

const loadPins = () => call(commands.plandoPins());

/** Props for {@link PlandoMap}. */
interface PlandoMapProps {
  plando: Plando;
  options?: PlandoOptions;
}

/** The draft on the map: every check it can pin where it stands, a pinned
 * one drawn as its item. A click opens a check's card to pin or clear it,
 * or with an item picked in the drawer beside it, pins that item. Its
 * level, zoom and drawer stay as last left. */
export function PlandoMap({ plando, options }: PlandoMapProps) {
  const [loaded] = useMap.usePath("loaded");
  const [state] = useMap.usePath("state");
  const [error] = useMap.usePath("error");
  const pins = useLoad(loadPins, "pins", true);
  // Its hover is its own, apart from any other map's.
  const [panel] = useState(() => createPanel());
  useEffect(() => {
    void init();
  }, []);
  const failed = error ?? (pins.status === "error" ? pins.error : undefined);
  return (
    <LoadGate
      loaded={loaded && !!state && pins.status === "ok" && !!options}
      error={failed}
    >
      {state && pins.status === "ok" && options && (
        <PanelContext value={panel}>
          <Drawn
            base={state}
            spots={pins.data.spots}
            pinned={pins.data.pins}
            plando={plando}
            options={options}
          />
        </PanelContext>
      )}
    </LoadGate>
  );
}

/** Props for {@link Drawn}. */
interface DrawnProps {
  base: MapState;
  spots: Spot[];
  pinned: MapState["pins"];
  plando: Plando;
  options: PlandoOptions;
}

function Drawn({ base, spots, pinned, plando, options }: DrawnProps) {
  const [kept, setLevel] = useUi.usePath("plando.level");
  const level = known(base, kept);
  const [picked, setPicked] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const card = useCard(box, [picked, setPicked]);
  const rows = useMemo(
    () => plandoRows(spots, options, plando),
    [spots, options, plando],
  );
  const listed = useMemo(
    () => new Set(options.checks.map((c) => c.hash)),
    [options],
  );
  const state = useMemo(
    () => ({
      ...base,
      pins: pinned.filter((p) => listed.has(p.hash)),
      stones: [],
    }),
    [base, pinned, listed],
  );
  const onMap = new Set(state.pins.flatMap((p) => [p.hash, ...(p.also ?? [])]));
  const off = options.checks.filter((c) => !onMap.has(c.hash)).length;
  const checkOf = (hash: string | null) =>
    options.checks.find((c) => c.hash === hash);
  const hover = (r: Row | null) => (r ? card.enter(r.spot.hash) : card.leave());
  const store = useSaveConfig();
  const [drawer, setDrawer] = useUi.usePath("plando.drawer");
  const [stamp, setStamp] = useState<string | null>(null);
  useEffect(() => {
    if (!stamp) return;
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setStamp(null);
    window.addEventListener("keydown", esc);
    return () => window.removeEventListener("keydown", esc);
  }, [stamp]);
  // Holding an item, a click pins it there, or frees a check that has it
  // already. A check the settings don't deal still opens its card.
  const pick = (r: Row) => {
    const check = checkOf(r.spot.hash);
    if (!stamp || !check || check.needs) return setPicked(r.spot.hash);
    const hash = check.hash;
    void store(plando[hash] === stamp ? unplace(hash) : place(hash, stamp));
  };
  const showDrawer = (open: boolean) => {
    setDrawer(open);
    if (!open) setStamp(null);
  };
  return (
    <div className="flex flex-col gap-2">
      <div className="flex min-h-7 items-center gap-2">
        <p className="flex-1 text-ink-muted text-xs">
          {off > 0 &&
            `${count(off, "check")} aren't on the map. Pin them from the table`}
        </p>
        <Button
          variant="ghost"
          size="sm"
          aria-pressed={drawer}
          onClick={() => showDrawer(!drawer)}
        >
          {drawer ? (
            <PanelRightClose className="size-4" />
          ) : (
            <PanelRightOpen className="size-4" />
          )}
          Items
        </Button>
      </div>
      <div
        ref={box}
        className={cn(
          "flex h-[70vh] min-h-96 overflow-hidden rounded-lg border border-line",
          stamp && "[&_svg]:cursor-copy",
        )}
      >
        <div className="flex min-w-0 flex-1">
          <MapView
            state={state}
            rows={rows}
            all={rows}
            doors={[]}
            level={level}
            onLevel={setLevel}
            picked={picked}
            onPick={pick}
            onHover={hover}
            art
            keep="plando"
          />
        </div>
        {drawer && (
          <ItemDrawer
            items={options.items}
            outside={options.outside}
            stamp={stamp}
            onStamp={setStamp}
          />
        )}
      </div>
      <PlandoCard
        check={checkOf(card.picked.hash)}
        anchor={card.picked.anchor}
        pinned
        plando={plando}
        options={options}
        onClose={card.unpick}
      />
      <PlandoCard
        check={checkOf(card.hovered.hash)}
        anchor={card.hovered.anchor}
        pinned={false}
        plando={plando}
        options={options}
        onClose={card.unhover}
        onEnter={card.stay}
        onLeave={card.leave}
      />
    </div>
  );
}

/** Props for {@link PlandoCard}. */
interface PlandoCardProps extends MapCardProps {
  check: PlandoCheck | undefined;
  /** Clicked, so it offers the item picker, where hovered it only shows. */
  pinned: boolean;
  plando: Plando;
  options: PlandoOptions;
}

/** A check in a card beside its pin: where it is, what it held, and once
 * clicked, the item to pin there. */
function PlandoCard({
  check,
  pinned,
  plando,
  options,
  ...card
}: PlandoCardProps) {
  if (!check) return null;
  const actor = plando[check.hash];
  const name = options.items.find((i) => i.actor === actor)?.name ?? actor;
  return (
    <MapCard
      {...card}
      label={pinned ? "Plando check" : "Plando check preview"}
      className="flex w-96 flex-col gap-2"
    >
      <div>
        <p className="font-semibold">{check.place}</p>
        <p className="text-ink-muted text-xs">
          {check.area} · Vanilla: {check.vanilla}
        </p>
      </div>
      {!pinned ? (
        <p>{name ? `Pinned: ${name}` : "Free: the seed picks its item"}</p>
      ) : check.needs ? (
        <NeedsSetting setting={check.needs} />
      ) : (
        <PinItem
          key={check.hash}
          check={check}
          current={name}
          options={options}
        />
      )}
    </MapCard>
  );
}

/** Props for {@link PinItem}. */
interface PinItemProps {
  check: PlandoCheck;
  /** The pinned item's name, if any. */
  current: string | undefined;
  options: PlandoOptions;
}

/** The item picker for one check, Pin, and Unpin once pinned. */
function PinItem({ check, current, options }: PinItemProps) {
  const store = useSaveConfig();
  const { busy } = useRequest();
  const [item, setItem] = useState(current ?? "");
  const items = useMemo(() => itemLabels(options.items), [options]);
  const actor = items.get(item.trim())?.actor;
  const pin = () => {
    if (actor) void store(place(check.hash, actor));
  };
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex gap-2">
        <ItemField
          items={items}
          value={item}
          onChange={setItem}
          onEnter={pin}
        />
        <Button
          variant="secondary"
          disabled={busy || !actor || item.trim() === current}
          onClick={pin}
        >
          Pin
        </Button>
        {current !== undefined && (
          <Button
            variant="ghost"
            disabled={busy}
            onClick={() => {
              setItem("");
              void store(unplace(check.hash));
            }}
          >
            Unpin
          </Button>
        )}
      </div>
      {item.trim() && !actor && (
        <p className="text-ink-muted text-xs">
          Not an item the pool holds. Pick one from the list
        </p>
      )}
    </div>
  );
}
