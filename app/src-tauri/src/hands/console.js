// Keeps what the page says to its console, for `zootr app log`.
(() => {
  const MOST = 200;
  const lines = [];
  const keep = (kind, parts) => {
    const text = (p) => {
      if (p instanceof Error) return p.stack || String(p);
      if (typeof p === "string") return p;
      try {
        return JSON.stringify(p) ?? String(p);
      } catch {
        return String(p);
      }
    };
    const at = new Date().toTimeString().slice(0, 8);
    lines.push(`${at}  ${kind.padEnd(5)}  ${parts.map(text).join(" ")}`);
    if (lines.length > MOST) lines.shift();
  };
  for (const kind of ["debug", "log", "info", "warn", "error"]) {
    const own = console[kind];
    console[kind] = (...parts) => {
      keep(kind, parts);
      own.apply(console, parts);
    };
  }
  addEventListener("error", (e) => keep("error", [e.error ?? e.message]));
  addEventListener("unhandledrejection", (e) => keep("error", [e.reason]));
  window.__zootrConsole = lines;
})();
