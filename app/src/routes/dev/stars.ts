import { type DevStars, useUi } from "@/stores/ui";

/** `list` with `key` added at the end, or taken out when it's there. */
export const toggled = (list: string[], key: string) =>
  list.includes(key) ? list.filter((k) => k !== key) : [...list, key];

/** One key's star: whether it's on, and its toggle. Subscribes to that
 * key alone, so a row starring itself doesn't redraw every other row. */
export function useStar(kind: keyof DevStars, key: string) {
  const on = useUi((s) => s.dev.stars[kind].includes(key));

  const toggle = () =>
    useUi.setPath(`dev.stars.${kind}`, (l: string[]) => toggled(l, key));

  return { on, toggle };
}

/** One kind of star: what's starred, and a toggle for one key. */
export function useStars(kind: keyof DevStars) {
  const [list, setList] = useUi.usePath(`dev.stars.${kind}`);

  return {
    list,
    has: (key: string) => list.includes(key),
    toggle: (key: string) => setList((l) => toggled(l, key)),
  };
}
