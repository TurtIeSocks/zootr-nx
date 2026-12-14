import {
  cloneElement,
  type FocusEvent,
  type PointerEvent,
  type ReactElement,
  type ReactNode,
  useRef,
  useState,
} from "react";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";

/** How long the pointer rests before a tip shows. A native `title`
 * waits as long as the OS likes, which is why the app has none. */
const TIP_MS = 150;

/** Props for {@link Tip}. */
export interface TipProps {
  /** Nothing shows while it's empty. */
  tip: ReactNode;
  /** Makes the child a tab stop, so a keyboard user can reach the tip. For
   * a child that isn't a control, like a badge. */
  focusable?: boolean;
  /** Wraps the child in a span: a disabled control gets no pointer
   * events, so the tip couldn't say why it's disabled. */
  wrap?: boolean;
  /** Room for a table: a wider tip. */
  wide?: boolean;
  /** Makes the tooltip only once the pointer or focus first reaches the
   * child, for a long list whose rows each carry one: a tooltip made on
   * every row's draw slows the list's. */
  lazy?: boolean;
  /** One element that takes a ref and spreads its props. */
  children: ReactElement<ArmProps>;
}

/** The app's one hover hint. It says what the element doesn't already
 * show (an icon's meaning, a cut-off text in full, a shortcut, why it's
 * disabled), never its own label again. */
export function Tip({ tip, focusable, wrap, wide, lazy, children }: TipProps) {
  const [armed, setArmed] = useState<"pointer" | "focus" | undefined>(
    lazy ? undefined : "pointer",
  );

  const child = wrap ? (
    <span className="inline-flex">{children}</span>
  ) : (
    children
  );

  if (tip == null || tip === false || tip === "") return children;

  if (!armed) return arming(child, focusable, setArmed);

  return (
    <Tooltip delayDuration={TIP_MS} defaultOpen={armed === "focus"}>
      <TooltipTrigger asChild tabIndex={focusable ? 0 : undefined}>
        {armed === "focus" ? cloneElement(child, { autoFocus: true }) : child}
      </TooltipTrigger>
      <TooltipContent
        className={cn("whitespace-pre-line", wide && "max-w-[440px]")}
      >
        {tip}
      </TooltipContent>
    </Tooltip>
  );
}

/** A lazy tip's child before its tooltip is made: the first pointer or
 * focus on it makes it, after the child's own handler. Made on focus, the
 * child is drawn anew, so it takes focus back and the tip opens. */
function arming(
  child: ReactElement<ArmProps>,
  focusable: boolean | undefined,
  arm: (by: "pointer" | "focus") => void,
) {
  const { onPointerEnter, onFocus } = child.props;
  return cloneElement(child, {
    tabIndex: focusable ? 0 : child.props.tabIndex,
    onPointerEnter: (e: PointerEvent) => {
      onPointerEnter?.(e);
      arm("pointer");
    },
    onFocus: (e: FocusEvent) => {
      onFocus?.(e);
      arm("focus");
    },
  });
}

/** The props {@link arming} adds to a lazy tip's child. */
interface ArmProps {
  tabIndex?: number;
  autoFocus?: boolean;
  onPointerEnter?: (e: PointerEvent) => void;
  onFocus?: (e: FocusEvent) => void;
}

/** Props for {@link CutText}. */
interface CutTextProps {
  text: string;
  className?: string;
}

/** One line of text, cut off with an ellipsis when it doesn't fit, and
 * shown whole on hover only then. */
export function CutText({ text, className }: CutTextProps) {
  const ref = useRef<HTMLSpanElement>(null);

  const [open, setOpen] = useState(false);

  const cut = () => {
    const el = ref.current;
    return el !== null && el.scrollWidth > el.clientWidth;
  };

  return (
    <Tooltip
      delayDuration={TIP_MS}
      open={open}
      onOpenChange={(o) => setOpen(o && cut())}
    >
      <TooltipTrigger asChild>
        <span ref={ref} className={cn("truncate", className)}>
          {text}
        </span>
      </TooltipTrigger>
      <TooltipContent className="max-w-xl whitespace-pre-wrap break-words">
        {text}
      </TooltipContent>
    </Tooltip>
  );
}
