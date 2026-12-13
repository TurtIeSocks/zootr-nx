import { create } from "zustand";
import { dotPath } from "zustand-dot";
import { commands, events, type Line } from "@/bindings";
import { call, message } from "@/lib/api";
import { type AppLog, add, EMPTY } from "@/lib/logs/lines";

/** The open run's log: what its `app.log` kept, then its lines as the app
 * logs them. Follow a run with {@link followRunLog}. */
export const useRunLog = create<AppLog>()(dotPath((): AppLog => EMPTY));

/** Fills the store with run `run`'s log and keeps adding its new lines,
 * until the returned stop. A live line is numbered past the file's, by its
 * place in the app's log. */
export function followRunLog(run: string): () => void {
  useRunLog.setState(EMPTY, true);
  let stopped = false;
  let base: { count: number; after: number } | undefined;
  const early: Line[] = [];
  const push = (line: Line) => {
    if (!base || line.seq < base.after) return;
    const seq = base.count + line.seq - base.after;
    useRunLog.setState((s) => add(s, [{ ...line, seq }]));
  };
  const unlisten = events.appLog.listen(({ payload }) => {
    if (stopped || payload.run !== run) return;
    if (base) push(payload);
    else early.push(payload);
  });
  void (async () => {
    try {
      const { lines, file, after } = await call(commands.runLog(run));
      if (stopped) return;
      base = { count: lines.length, after };
      useRunLog.setState((s) => ({ ...add(s, lines), file, unsaved: null }));
      for (const line of early.splice(0)) push(line);
    } catch (e) {
      if (!stopped) useRunLog.setPath("error", message(e));
    }
  })();
  return () => {
    stopped = true;
    void unlisten.then((stop) => stop());
  };
}
