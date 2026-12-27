/** Where the mark `el` is drawn in stands: x and z. */
export const standsAt = (el: Element) =>
  (el.closest("g[transform]")?.getAttribute("transform") ?? "")
    .match(/^translate\((\S+) (\S+)\)$/)
    ?.slice(1);
