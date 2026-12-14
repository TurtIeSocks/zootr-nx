import {
  commands,
  type Landing,
  type MapPart,
  type MapShortcut,
} from "@/bindings";
import {
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
} from "@/components/ui/dropdown-menu";
import { usePanelStore } from "@/features/map-view/panel-store";
import { call } from "@/lib/api";

/** Props for {@link PartsMenu}. */
interface PartsMenuProps {
  label: string;
  /** Each with a landing, the one to lead with first. */
  parts: MapPart[];
  /** Its warps to a moment of the game, after the parts. */
  shortcuts: MapShortcut[];
}

/** A menu's warps to `parts` under `label`: the first's in line, each
 * other's in its own submenu, then each of `shortcuts`. */
export function PartsMenu({ label, parts, shortcuts }: PartsMenuProps) {
  const [first, ...rest] = parts;

  return (
    <>
      <DropdownMenuLabel>{label}</DropdownMenuLabel>
      {first && <Landings part={first} />}
      {rest.length > 0 && <DropdownMenuSeparator />}
      {rest.map((p) => (
        <DropdownMenuSub key={`${p.map}-${p.room}`}>
          <DropdownMenuSubTrigger>{p.label}</DropdownMenuSubTrigger>
          <DropdownMenuSubContent>
            <Landings part={p} />
          </DropdownMenuSubContent>
        </DropdownMenuSub>
      ))}
      <Shortcuts shortcuts={shortcuts} />
    </>
  );
}

/** A menu's warps to a moment of the game, each set up as playing there
 * leaves it. */
function Shortcuts({ shortcuts }: { shortcuts: MapShortcut[] }) {
  const store = usePanelStore();

  if (shortcuts.length === 0) return null;

  return (
    <>
      <DropdownMenuSeparator />
      <DropdownMenuLabel className="text-ink-muted text-xs">
        Shortcuts
      </DropdownMenuLabel>
      {shortcuts.map((s) => (
        <DropdownMenuItem
          key={s.label}
          onSelect={() =>
            void store
              .getState()
              .dev.warping?.run(() => call(commands.devTakeShortcut(s.label)))
          }
        >
          {s.label}
        </DropdownMenuItem>
      ))}
    </>
  );
}

/** A part's "Warp here", to its landing nearest its middle, then its
 * others. */
function Landings({ part }: { part: MapPart }) {
  const store = usePanelStore();

  const go = (l: Landing) =>
    void store
      .getState()
      .dev.warping?.run(() =>
        call(commands.devWarpPart(l.place, l.beside, l.spot)),
      );
  const [first, ...others] = part.landings;

  if (!first) return null;

  return (
    <>
      <DropdownMenuItem onSelect={() => go(first)}>
        Warp here
        <span className="ml-auto text-ink-muted text-xs">{first.label}</span>
      </DropdownMenuItem>
      {others.length > 0 && (
        <>
          <DropdownMenuSeparator />
          <DropdownMenuLabel className="text-ink-muted text-xs">
            {others[0]?.label.startsWith("beside")
              ? "Other placements"
              : first.beside
                ? "Other doors"
                : "Other arrivals"}
          </DropdownMenuLabel>
          {others.map((l) => (
            <DropdownMenuItem
              key={`${l.place}-${l.beside}`}
              onSelect={() => go(l)}
            >
              {l.label}
            </DropdownMenuItem>
          ))}
        </>
      )}
    </>
  );
}
