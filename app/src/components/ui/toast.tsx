import { CircleAlert, CircleCheck, Info, Loader2, X } from "lucide-react";
import { Toast as ToastPrimitive } from "radix-ui";
import { useState } from "react";
import { errorParts } from "@/lib/api";
import { showInLogs } from "@/lib/logs/attention";
import {
  SHOWN_MS,
  type ToastItem,
  type ToastKind,
  toast,
  useToasts,
} from "@/lib/toast";
import { cn } from "@/lib/utils";
import { reportBug } from "@/stores/report";

/** What each kind shows beside its words. */
const MARKS: Record<ToastKind, { Icon: typeof Info; className: string }> = {
  error: { Icon: CircleAlert, className: "text-danger-ink" },
  success: { Icon: CircleCheck, className: "text-primary-ink" },
  info: { Icon: Info, className: "text-info-ink" },
  progress: { Icon: Loader2, className: "animate-spin text-ink-muted" },
};

/** The toasts of this window, bottom right, three at most. Mount it once,
 * in the window's root. */
export function Toaster() {
  const items = useToasts();

  return (
    <ToastPrimitive.Provider label="Notifications" swipeDirection="right">
      {items.map((item) => (
        <ToastCard key={item.id} item={item} />
      ))}
      <ToastPrimitive.Viewport
        data-slot="toast-viewport"
        className="fixed right-4 bottom-4 z-100 flex w-90 max-w-[calc(100vw-2rem)] flex-col gap-2 outline-none"
      />
    </ToastPrimitive.Provider>
  );
}

/** One toast: its icon, words, action and a way to close it. */
function ToastCard({ item }: { item: ToastItem }) {
  const { kind, onOpen, lasting } = item;

  const { Icon, className } = MARKS[kind];

  return (
    <ToastPrimitive.Root
      data-slot="toast"
      type={kind === "error" ? "foreground" : "background"}
      duration={
        !lasting && (kind === "success" || kind === "info")
          ? SHOWN_MS
          : Number.POSITIVE_INFINITY
      }
      onOpenChange={(o) => !o && toast.dismiss(item.id)}
      className={cn(
        "relative flex animate-rise items-start gap-2.5 rounded-xl border border-line bg-surface-raised py-2.5 pr-8 pl-3 text-[13px] text-ink shadow-lg",
        onOpen && "cursor-pointer",
      )}
      onClick={onOpen}
    >
      <Icon className={cn("mt-0.5 size-4 shrink-0", className)} />
      <ToastBody item={item} />
      {kind !== "progress" && (
        <ToastPrimitive.Close
          aria-label="Dismiss"
          className="absolute top-2 right-2 cursor-pointer rounded-sm p-0.5 text-ink-muted hover:text-ink"
          onClick={(e) => e.stopPropagation()}
        >
          <X className="size-3.5" />
        </ToastPrimitive.Close>
      )}
    </ToastPrimitive.Root>
  );
}

/** The words of a toast and what's under them: its details, step, progress
 * and actions. Holds whether the details show. */
function ToastBody({ item }: { item: ToastItem }) {
  const [open, setOpen] = useState(false);

  const { kind, text, step, fraction, action, at } = item;

  const { said, details } = errorParts(text);

  return (
    <div className="flex min-w-0 flex-1 flex-col gap-1">
      <ToastPrimitive.Description className="break-words">
        {said}
        {details && (
          <button
            type="button"
            aria-expanded={open}
            className="ml-1.5 cursor-pointer text-ink-muted underline underline-offset-2"
            onClick={(e) => {
              e.stopPropagation();
              setOpen(!open);
            }}
          >
            Details
          </button>
        )}
      </ToastPrimitive.Description>
      {details && open && (
        <p className="max-h-40 select-text overflow-auto whitespace-pre-wrap break-words font-mono text-[11.5px] text-ink-muted">
          {details}
        </p>
      )}
      {step && <p className="text-ink-muted">{step}</p>}
      {kind === "progress" && fraction !== undefined && (
        <div
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(fraction * 100)}
          className="h-1 overflow-hidden rounded-full bg-surface-sunken"
        >
          <div
            className="h-full bg-primary"
            style={{ width: `${Math.round(fraction * 100)}%` }}
          />
        </div>
      )}
      {(action || kind === "error") && (
        <div className="flex gap-3">
          {action && (
            <ToastAction
              label={action.label}
              stays={kind === "progress"}
              run={() => {
                action.run();
                if (kind !== "progress") toast.dismiss(item.id);
              }}
            />
          )}
          {kind === "error" && (
            <>
              <ToastAction
                label="Show in Logs"
                run={() => {
                  showInLogs(text, at);
                  toast.dismiss(item.id);
                }}
              />
              <ToastAction
                label="Report a bug"
                run={() => {
                  reportBug(text);
                  toast.dismiss(item.id);
                }}
              />
            </>
          )}
        </div>
      )}
    </div>
  );
}

/** A toast's text button. */
/** Props for {@link ToastAction}. */
interface ToastActionProps {
  label: string;
  run: () => void;
  /** Leaves the toast up: work under way says how it ended in it. */
  stays?: boolean;
}

function ToastAction({ label, run, stays = false }: ToastActionProps) {
  const button = (
    <button
      type="button"
      className="w-fit cursor-pointer font-medium text-primary-ink underline underline-offset-2"
      onClick={(e) => {
        e.stopPropagation();
        run();
      }}
    >
      {label}
    </button>
  );

  if (stays) return button;

  return (
    <ToastPrimitive.Action altText={label} asChild>
      {button}
    </ToastPrimitive.Action>
  );
}
