import { ArrowDown } from "lucide-react";
import {
  type ReactNode,
  type RefObject,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { useLogStore } from "@/components/log-view/use-selection";
import { Button } from "@/components/ui/button";

/** Props for {@link Tail}. */
interface TailProps {
  /** The lines shown, by id: ids at or past {@link next} are new. A late
   * line slotted in below it is shown but not counted. */
  shown: { id: number }[];
  /** The next line's id, read when following stops. */
  next: () => number;
  /** The scrolling box, for a caller that measures it. */
  box?: RefObject<HTMLDivElement | null>;
  /** What it says while no line is shown. */
  empty?: ReactNode;
  children: ReactNode;
}

/** A log's scrolling box, inside a `LogScope`, following new lines while
 * scrolled to the bottom. Over it, a button counts what arrived since and jumps back down.
 * A press off every line clears the selection. */
export function Tail({ shown, next, box: given, empty, children }: TailProps) {
  const own = useRef<HTMLDivElement>(null);
  const store = useLogStore();

  const [follow, setFollow] = useState(true);

  const box = given ?? own;

  const scrolled = () => {
    const el = box.current;
    if (!el) return;
    const bottom = el.scrollHeight - el.scrollTop - el.clientHeight < 8;
    if (bottom === follow) return;
    setFollow(bottom);
  };

  // The lines a range or ⌘A picks from, as drawn.
  useLayoutEffect(() => store.setState({ shown }), [store, shown]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: scrolls again as rows arrive
  useLayoutEffect(() => {
    if (follow && box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [follow, shown.length]);

  return (
    <div className="relative min-h-0 flex-1">
      <div
        ref={box}
        onScroll={scrolled}
        onPointerDown={(e) => {
          if (!(e.target as Element).closest("[data-line], [data-header]"))
            store.getState().clear();
        }}
        className="h-full overflow-auto pb-1 font-mono text-xs leading-[18px]"
      >
        {children}
        {shown.length === 0 && empty && (
          <p className="px-4 py-12 text-center font-sans text-ink-muted text-sm">
            {empty}
          </p>
        )}
      </div>
      <NewLines
        follow={follow}
        shown={shown}
        next={next}
        onJump={() => setFollow(true)}
      />
    </div>
  );
}

/** Props for {@link NewLines}. */
interface NewLinesProps extends Pick<TailProps, "shown" | "next"> {
  /** Whether the box follows new lines. */
  follow: boolean;
  /** Called to follow again. */
  onJump: () => void;
}

/** Over the box while it's scrolled up, counting the lines that arrived since
 * it stopped following. It keeps the line it stopped at itself, so only it
 * draws as lines arrive. */
function NewLines({ follow, shown, next, onJump }: NewLinesProps) {
  const [seen, setSeen] = useState(0);

  const stamp = useEffectEvent(() => setSeen(next()));

  const waiting = follow ? 0 : shown.filter((r) => r.id >= seen).length;

  useLayoutEffect(() => {
    if (!follow) stamp();
  }, [follow]);

  if (waiting === 0) return null;

  return (
    <Button
      variant="secondary"
      size="sm"
      className="absolute bottom-3 left-1/2 -translate-x-1/2 shadow-md"
      onClick={onJump}
    >
      {waiting} new
      <ArrowDown />
    </Button>
  );
}
