import { PanelRightClose, PanelRightOpen } from "lucide-react";
import {
  type ComponentProps,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  commands,
  type MapState,
  type PlandoOptions,
  type Row,
  type Spot,
} from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { LoadGate } from "@/components/load-gate";
import {
  createPanel,
  MapView,
  PanelContext,
  usePanel,
  usePanelStore,
} from "@/features/map-view";
import { call } from "@/lib/api";
import { count } from "@/lib/format";
import { known } from "@/lib/map/levels";
import { type Plando, place, plandoRows, unplace } from "@/lib/plando";
import { useLoad } from "@/lib/use-load";
import { useSaveDraft } from "@/lib/use-save-config";
import { cn } from "@/lib/utils";
import { HoveredPlandoCard } from "@/routes/settings/hovered-plando-card";
import { PickedPlandoCard } from "@/routes/settings/picked-plando-card";
import { PlandoDrawer } from "@/routes/settings/plando-drawer";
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
  const loaded = useMap((s) => s.loaded);
  const state = useMap((s) => s.state);
  const error = useMap((s) => s.error);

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
  const panel = usePanelStore();
  const box = useRef<HTMLDivElement>(null);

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

  const store = useSaveDraft();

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
    if (!stamp || !check || check.needs)
      return panel.setState({ own: r.spot.hash });
    const hash = check.hash;
    void store(plando[hash] === stamp ? unplace(hash) : place(hash, stamp));
  };

  return (
    <div className="flex flex-col gap-2">
      <div className="flex min-h-7 items-center gap-2">
        <p className="flex-1 text-ink-muted text-xs">
          {off > 0 &&
            `${count(off, "check")} aren't on the map. Pin them from the table`}
        </p>
        <ItemsToggle onClose={() => setStamp(null)} />
      </div>
      <div
        ref={box}
        className={cn(
          "flex h-[70vh] min-h-96 overflow-hidden rounded-lg border border-line",
          stamp && "[&_svg]:cursor-copy",
        )}
      >
        <div className="flex min-w-0 flex-1">
          <PlandoView base={base} state={state} rows={rows} onPick={pick} />
        </div>
        <DrawerSlot
          items={options.items}
          outside={options.outside}
          stamp={stamp}
          onStamp={setStamp}
        />
      </div>
      <PickedPlandoCard box={box} plando={plando} options={options} />
      <HoveredPlandoCard box={box} plando={plando} options={options} />
    </div>
  );
}

/** Props for {@link PlandoView}. */
interface PlandoViewProps {
  base: MapState;
  state: MapState;
  rows: Row[];
  onPick: (row: Row) => void;
}

/** The map itself, at the level last left on `base` and with the map's own
 * pick marked. Subscribes to that level and that pick. */
function PlandoView({ base, state, rows, onPick }: PlandoViewProps) {
  const [kept, setLevel] = useUi.usePath("plando.level");

  const picked = usePanel((s) => s.own);
  const { hoverRow } = usePanelStore().getState();

  return (
    <MapView
      state={state}
      rows={rows}
      all={rows}
      doors={[]}
      level={known(base, kept)}
      onLevel={setLevel}
      picked={picked}
      onPick={onPick}
      onHover={hoverRow}
      art
      keep="plando"
    />
  );
}

/** Opens and closes the item drawer, and tells `onClose` when it closes.
 * Subscribes to whether the drawer is open. */
function ItemsToggle({ onClose }: { onClose: () => void }) {
  const [drawer, setDrawer] = useUi.usePath("plando.drawer");

  return (
    <GhostButton
      aria-pressed={drawer}
      onClick={() => {
        setDrawer(!drawer);
        if (drawer) onClose();
      }}
    >
      {drawer ? (
        <PanelRightClose className="size-4" />
      ) : (
        <PanelRightOpen className="size-4" />
      )}
      Items
    </GhostButton>
  );
}

/** The item drawer beside the map while it's open. Subscribes to whether
 * it is. */
function DrawerSlot(props: ComponentProps<typeof PlandoDrawer>) {
  const drawer = useUi((s) => s.plando.drawer);

  if (!drawer) return null;

  return <PlandoDrawer {...props} />;
}
