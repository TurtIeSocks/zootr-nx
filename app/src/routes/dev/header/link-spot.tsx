import { Navigation } from "lucide-react";
import { commands, type Info } from "@/bindings";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { ValueInput } from "@/components/value-input";
import { call } from "@/lib/api";
import { send, useCanSend, useDev } from "@/stores/dev";

/** The point's field: three numbers, as a GameData vector's. */
const POINT: Info = {
  kind: "Vector3f",
  input: "vector",
  choices: [],
  default: null,
};

const POSITIONS = [0, 1, 2];

/** A float as the header shows it, or `?` where the game gave none. */
const shown = (f: number | null | undefined) =>
  f == null ? "?" : f.toFixed(1);

/** `x,y,z` as numbers, or null while one isn't a number. */
const point = (typed: string) => {
  const parts = typed.split(",").map((p) => p.trim());
  const at = parts.map(Number);
  const whole = parts.length === 3 && parts.every((p) => p !== "");
  return whole && at.every(Number.isFinite)
    ? (at as [number, number, number])
    : null;
};

/** Fills the warp's field with where Link stands. */
const fill = () =>
  useDev.setPath(
    "warpTo",
    (useDev.getState().here?.at ?? []).map(shown).join(","),
  );

/** Where Link stands, x y z, read live. A click opens a warp to any point
 * of the map, filled with where he stands. Gone until a read. */
export function LinkSpot() {
  const known = useDev((s) => s.here !== undefined);

  if (!known) return null;

  return (
    <Popover onOpenChange={(open) => open && fill()}>
      <Tip tip="Warp to a point">
        <PopoverTrigger asChild>
          <Button
            size="sm"
            variant="secondary"
            className="type-mono tabular-nums"
          >
            <LinkPosition />
          </Button>
        </PopoverTrigger>
      </Tip>
      <PopoverContent className="w-72" align="start">
        <WarpForm />
      </PopoverContent>
    </Popover>
  );
}

/** The point Link stands at. Takes the trigger's props. */
function LinkPosition() {
  const at = useDev((s) => s.here?.at);

  return POSITIONS.map((i) => shown(at?.[i])).join(" ");
}

/** Warps to the point typed, if it is one. */
const warp = () => {
  const at = point(useDev.getState().warpTo);
  if (at)
    void send("warp", `warp to ${at.join(", ")}`, () =>
      call(commands.devWarpTo(at)),
    );
};

/** The point to warp to, and the warp. Enter warps too. */
function WarpForm() {
  return (
    <form
      className="flex flex-col gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        warp();
      }}
    >
      <PointField />
      <WarpButton />
    </form>
  );
}

/** The point's three numbers. */
function PointField() {
  const typed = useDev((s) => s.warpTo);

  return (
    <ValueInput
      info={POINT}
      label="Warp to"
      value={typed}
      onChange={(v) => useDev.setPath("warpTo", v)}
    />
  );
}

/** Off while a request runs or the point isn't three numbers. */
function WarpButton() {
  const typed = useDev((s) => s.warpTo);

  const can = useCanSend();

  return (
    <Button type="submit" size="sm" disabled={!can || !point(typed)}>
      <Navigation />
      Warp
    </Button>
  );
}
