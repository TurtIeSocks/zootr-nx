import {
  createContext,
  use,
  useCallback,
  useMemo,
  useRef,
  useState,
} from "react";
import { message } from "@/lib/api";
import { toast } from "@/lib/toast";

/** What the last request said back, or why it failed. */
export interface Said {
  /** False when it failed. */
  ok: boolean;
  text: string;
}

/** A request: whether it's running, what it said, and how to run or clear
 * it. */
export interface RequestController {
  /** A request is running. */
  busy: boolean;
  /** What the last one said, until the next one starts or `clear`. */
  said: Said | undefined;
  /** Why the last one failed, when it did and the request is `inline`. */
  error: string | undefined;
  /** Runs `req` unless one is already running. A string it returns becomes
   * what it said; anything else says nothing. A throw becomes a toast, or
   * with `inline` the error. */
  run: (req: () => Promise<unknown>) => Promise<void>;
  /** Drops what the last one said. */
  clear: () => void;
}

/** How a request shows its failures. */
export interface RequestOptions {
  /** Keeps a failure as `error` for the caller to draw, where the eye
   * already is (a dialog, the unsaved bar). Otherwise a failure is a
   * toast and `error` stays empty. */
  inline?: boolean;
}

/** Makes a request of the caller's own: one at a time, keeping what it said
 * and, when `inline`, why it failed. A component may make more than one. */
export function useRequestState({
  inline = false,
}: RequestOptions = {}): RequestController {
  const running = useRef(false);

  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState<Said>();

  const run = useCallback(
    async (req: () => Promise<unknown>) => {
      if (running.current) return;
      running.current = true;
      setBusy(true);
      setSaid(undefined);
      try {
        const result = await req();
        if (typeof result === "string") setSaid({ ok: true, text: result });
      } catch (e) {
        if (inline) setSaid({ ok: false, text: message(e) });
        else toast.error(e);
      } finally {
        running.current = false;
        setBusy(false);
      }
    },
    [inline],
  );
  const clear = useCallback(() => setSaid(undefined), []);

  return useMemo(
    () => ({
      busy,
      said,
      error: said?.ok ? undefined : said?.text,
      run,
      clear,
    }),
    [busy, said, run, clear],
  );
}

/** The actions of the request around a subtree. Its value keeps its
 * identity for the provider's life. Kept apart from the provider, so the
 * provider's file exports only components and Fast Refresh keeps its
 * state. */
export const RequestActionsContext = createContext<Pick<
  RequestController,
  "run" | "clear"
> | null>(null);

/** Whether the request around a subtree is running. */
export const RequestBusyContext = createContext<boolean | null>(null);

/** What the request around a subtree said, held in a box so that "said
 * nothing" is not the missing provider. */
export const RequestSaidContext = createContext<{
  said: Said | undefined;
} | null>(null);

function useActions() {
  const actions = use(RequestActionsContext);

  if (!actions)
    throw new Error(
      "The request hooks have to be used within <RequestProvider>",
    );

  return actions;
}

/** Runs a request in the `RequestProvider` around the caller. Never changes,
 * so the caller doesn't redraw for the request. */
export function useRun() {
  return useActions().run;
}

/** Drops what the request around the caller said. Never changes. */
export function useClearSaid() {
  return useActions().clear;
}

/** Whether the request around the caller is running. */
export function useBusy() {
  const busy = use(RequestBusyContext);

  if (busy === null)
    throw new Error("useBusy has to be used within <RequestProvider>");

  return busy;
}

/** What the request around the caller last said. */
export function useSaid() {
  const box = use(RequestSaidContext);

  if (!box) throw new Error("useSaid has to be used within <RequestProvider>");

  return box.said;
}

/** Why the request around the caller last failed, when it did and the
 * request is `inline`. */
export function useRequestError() {
  const said = useSaid();

  return said?.ok ? undefined : said?.text;
}
