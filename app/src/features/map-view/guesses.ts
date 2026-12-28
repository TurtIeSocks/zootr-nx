import type {
  DevCheckRule,
  DevRoom,
  DevRooms,
  DevSwitch,
  LinkLine,
} from "@/bindings";
import { NO_GUESS, openPick, pickOf } from "@/features/map-view/dev-picks";
import { backOf, linkKey, paired } from "@/features/map-view/links";
import { isPart } from "@/features/map-view/rooms-data";
import { useUi } from "@/stores/ui";

/** What a map's hand-owned places hold that isn't reviewed yet. */

/** A link not reviewed yet, and the link back while the two are a pair. */
export interface GuessedLink {
  /** Its own {@link linkKey}, by which it's shown. */
  key: string;
  link: LinkLine;
  back: LinkLine | null;
  /** The part it leaves. */
  room: DevRoom;
}

/** An entry not reviewed yet, and the part it stands in. */
interface GuessedIn<T> {
  room: DevRoom;
  entry: T;
}

/** Everything on a map that isn't reviewed yet. */
export interface Guesses {
  links: GuessedLink[];
  checks: GuessedIn<DevCheckRule>[];
  switches: GuessedIn<DevSwitch>[];
}

/** The guesses of a map, a pair of links as one. */
export function guessesOf({ rooms, links }: DevRooms): Guesses {
  const own = rooms.filter((r) => r.drawn);
  const seen = new Set<LinkLine>();
  const guessed = links.flatMap((link): GuessedLink[] => {
    const at = { room: link.from_room, part: link.from };
    const room = own.find((r) => isPart(r, at));
    if (!room || !link.line.guess || seen.has(link)) return [];
    const other = backOf(links, link);
    const back = other && paired(link, other) ? other : null;
    if (back) seen.add(back);
    return [{ key: linkKey(link), link, back, room }];
  });
  const within = <T extends { guess: boolean }>(of: (r: DevRoom) => T[]) =>
    own.flatMap((room) =>
      of(room)
        .filter((e) => e.guess)
        .map((entry) => ({ room, entry })),
    );
  return {
    links: guessed,
    checks: within((r) => r.rules),
    switches: within((r) => r.switches),
  };
}

/** How many rows `guesses` list as. */
export const countOf = ({ links, checks, switches }: Guesses) =>
  links.length + checks.length + switches.length;

/** Lists the guesses of `map`, with guess `id` shown on it. */
export const showGuess = (map: string, id = NO_GUESS) =>
  openPick({ kind: "guesses", map, id });

/** Opens the list of `map`'s guesses, with every link on the map. */
export function openGuesses(map: string) {
  useUi.setPath("mapLinks", true);
  useUi.setPath("mapDerived", true);
  showGuess(map);
}

/** The guess shown while the pick `picked` is the list of `map`'s: none
 * while it isn't, and {@link NO_GUESS} while it shows none. */
export function guessShown(picked: string | null, map: string | null) {
  const pick = pickOf(picked);
  return pick?.kind === "guesses" && pick.map === map ? pick.id : null;
}

/** Whether guess `id` is one of `links`. */
export const among = (links: LinkLine[], id: string) =>
  links.some((l) => linkKey(l) === id);

/** Whether `id` shows `guess`, by it or by its way back. */
export const shows = ({ link, back }: GuessedLink, id: string) =>
  among(back ? [link, back] : [link], id);
