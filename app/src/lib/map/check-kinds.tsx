import type { ReactNode } from "react";
import type { CheckKind } from "@/bindings";

/** A filled shape on the 24 unit icon grid, holes cut where paths overlap. */
const shape = (d: string) => <path d={d} fillRule="evenodd" />;

/** The heart every heart icon starts from. */
const HEART = "M12 21 3.6 12.8A5 5 0 0 1 12 6.3a5 5 0 0 1 8.4 6.5z";

/** A rupee, its facet cut out. */
const RUPEE = "M12 2l5 5v10l-5 5-5-5V7zM12 6.5l2 2v7l-2 2-2-2v-7z";

/** Each kind's name and its icon, drawn on a 24 unit grid. */
export const KINDS: Record<CheckKind, { label: string; icon: ReactNode }> = {
  chest: {
    label: "Chest",
    icon: shape(
      "M3 9.5V8a4 4 0 0 1 4-4h10a4 4 0 0 1 4 4v1.5zM3 11h18v9H3zM10.5 11h3v3.5h-3z",
    ),
  },
  pot: {
    label: "Pot",
    icon: shape(
      "M8 3h8v2.2h-1.2v1.4c3 1.2 5.2 3.8 5.2 7.4 0 4.4-3.6 7-8 7s-8-2.6-8-7c0-3.6 2.2-6.2 5.2-7.4V5.2H8z",
    ),
  },
  crate: {
    label: "Crate",
    icon: shape("M3 4h18v16H3zM5 8.8h14v1.6H5zM5 13.6h14v1.6H5z"),
  },
  rock: {
    label: "Rock",
    icon: shape("M3.5 17.5 5.5 10l4.5-4.5 5.5 1 4.5 4.5 1 6.5-3 3h-12z"),
  },
  grass: {
    label: "Grass",
    icon: shape(
      "M11.2 19C11 13 11.3 8 12.4 3c1.2 5 1.4 10 1 16zM9.4 19C8.6 15 7 11.6 4 8.5c3.8 2 6 5.5 7 10.5zM14.6 19c.8-4 2.4-7.4 5.4-10.5-3.8 2-6 5.5-7 10.5zM4 19h16v2H4z",
    ),
  },
  bush: {
    label: "Bush",
    icon: shape(
      "M12 4a4 4 0 0 1 3.9 3.1A4 4 0 0 1 19 14a4 4 0 0 1-4 4h-2.2v3h-1.6v-3H9a4 4 0 0 1-4-4 4 4 0 0 1 3.1-6.9A4 4 0 0 1 12 4z",
    ),
  },
  tree: {
    label: "Tree",
    icon: shape("M12 2l6 8h-3l4 6h-6v5h-2v-5H5l4-6H6z"),
  },
  hive: {
    label: "Beehive",
    icon: shape(
      "M12 2.5c2.8 0 4.8 1.8 5 4H7c.2-2.2 2.2-4 5-4zM6 8h12c.8 1.1 1.1 2.4 1.2 3.5H4.8C4.9 10.4 5.2 9.1 6 8zM4.8 13h14.4c-.1 1.3-.4 2.4-1 3.5H5.8c-.6-1.1-.9-2.2-1-3.5zM7 18h10c-1.3 1.6-3 2.5-5 2.5S8.3 19.6 7 18zM10.5 16.5a1.5 1.5 0 0 1 3 0z",
    ),
  },
  butterfly: {
    label: "Butterfly",
    icon: shape(
      "M11.2 7h1.6v12h-1.6zM10.6 11.5C8.8 7.6 5.8 5 3 5.2c-.6 3 .8 6 3.4 6.8-2 1-2.6 3.6-1.4 5.6 2 .6 4.4-1.4 5.6-4.4zM13.4 11.5c1.8-3.9 4.8-6.5 7.6-6.3.6 3-.8 6-3.4 6.8 2 1 2.6 3.6 1.4 5.6-2 .6-4.4-1.4-5.6-4.4zM10.4 3.5l1.6 3.5-.9.4-1.6-3.5zM13.6 3.5 12 7l.9.4 1.6-3.5z",
    ),
  },
  enemy: {
    label: "Enemy",
    icon: shape(
      "M4 3c.4 2.4 1.5 4 3.3 5A8 8 0 0 0 5 13.5C5 18 8 21 12 21s7-3 7-7.500A8 8 0 0 0 16.700 8C18.500 7 19.600 5.400 20 3c-2 1.700-4 2.600-5.800 2.900a9 9 0 0 0-4.400 0C8 5.600 6 4.700 4 3zM7.500 11.500l3.500 2-2.800 1.300zM16.500 11.500l-3.500 2 2.800 1.300zM9 17.200h6l-1.500 1.500-1.500-1-1.500 1z",
    ),
  },
  fairy: {
    label: "Fairy",
    icon: shape(
      "M12 9.5a3.5 3.5 0 1 1 0 7 3.5 3.5 0 0 1 0-7zM9.2 11C7.6 6.8 4.6 4.6 2.5 5.2c-.3 2.6 1.6 5.4 5.4 6.6zM14.8 11c1.6-4.2 4.6-6.4 6.7-5.8.3 2.6-1.6 5.4-5.4 6.6zM12 18.5l.9 2.5h-1.8z",
    ),
  },
  cow: {
    label: "Cow",
    icon: shape(
      "M7 8.5h10V15a5 5 0 0 1-10 0zM7 9 2.5 5.5 3.5 10zM17 9l4.5-3.5-1 4.5zM9 15.5a1.2 1.2 0 1 0 2.4 0 1.2 1.2 0 1 0-2.4 0zM12.6 15.5a1.2 1.2 0 1 0 2.4 0 1.2 1.2 0 1 0-2.4 0z",
    ),
  },
  sign: {
    label: "Sign",
    icon: shape("M4 4h16v9h-7v7h-2v-7H4z"),
  },
  scrub: {
    label: "Scrub",
    icon: shape(
      "M12 2l1.8 3.6L17.5 4l-.9 3.8 4 .9-3.6 2H7l-3.6-2 4-.9L6.5 4l3.7 1.6zM12 10a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11zM10.6 14.5h2.8v4h-2.8z",
    ),
  },
  shop: {
    label: "Shop",
    icon: shape(
      "M5.5 8h13l1 13h-15zM8.5 8V6.5a3.5 3.5 0 0 1 7 0V8h-1.8V6.5a1.7 1.7 0 0 0-3.4 0V8z",
    ),
  },
  heart: {
    label: "Heart piece",
    icon: shape(`${HEART}M11.2 7.5h1.6v12h-1.6zM5 12.2h14v1.6H5z`),
  },
  "boss-heart": { label: "Heart container", icon: shape(HEART) },
  skulltula: {
    label: "Gold Skulltula",
    icon: (
      <>
        {shape(
          "M12 7a5 5 0 1 1 0 10 5 5 0 0 1 0-10zM9.2 11a1.3 1.3 0 1 0 2.6 0 1.3 1.3 0 1 0-2.6 0zM12.2 11a1.3 1.3 0 1 0 2.6 0 1.3 1.3 0 1 0-2.6 0z",
        )}
        <path
          d="M7.5 10 3 7M7.2 12.5H2.5M7.5 14.5 3 17.5M8.8 16.2 6 21M16.5 10 21 7M16.8 12.5h4.7M16.5 14.5l4.5 3M15.2 16.2 18 21"
          fill="none"
          stroke="currentColor"
          strokeWidth={1.8}
          strokeLinecap="round"
        />
      </>
    ),
  },
  "silver-rupee": { label: "Silver rupee", icon: shape(RUPEE) },
  key: {
    label: "Small key",
    icon: shape(
      "M8 5a5 5 0 1 1 0 10A5 5 0 0 1 8 5zm0 3a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM13 8.8h8.5v2.7h-1.8V15h-2.6v-3.5H13z",
    ),
  },
  song: {
    label: "Song",
    icon: shape(
      "M9 17.5a3 3 0 1 1-1.8-2.75V5.2L19 3v11.5a3 3 0 1 1-1.8-2.75V7.3L9 8.8z",
    ),
  },
  reward: {
    label: "Dungeon reward",
    icon: shape(
      "M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20zm0 4.5 1.6 3.6 3.9.4-2.9 2.6.8 3.9L12 15l-3.4 2 .8-3.9-2.9-2.6 3.9-.4z",
    ),
  },
  prize: {
    label: "Minigame prize",
    icon: shape(
      "M7 3h10v5a5 5 0 0 1-10 0zM7 4.5H4V6a3.5 3.5 0 0 0 3 3.5zM17 4.5h3V6a3.5 3.5 0 0 1-3 3.5zM10.8 12.8h2.4v3.7h-2.4zM8 17h8v3.5H8z",
    ),
  },
  gift: {
    label: "Gift",
    icon: shape(
      "M3.5 8.5h17v4h-17zM5 14h14v7H5zM11 8.5h2v12.5h-2zM12 8.2C10.5 4.5 6.5 4.2 6.8 7.4zM12 8.2c1.5-3.7 5.5-4 5.2-.8z",
    ),
  },
  item: {
    label: "Other",
    icon: shape("M12 2l2.4 7.6L22 12l-7.6 2.4L12 22l-2.4-7.6L2 12l7.6-2.4z"),
  },
};

/** The kinds in the order the legend lists them. */
export const KIND_ORDER = Object.entries(KINDS)
  .sort(([, a], [, b]) => a.label.localeCompare(b.label))
  .map(([k]) => k) as CheckKind[];
