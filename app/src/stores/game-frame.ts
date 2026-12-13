import { create } from "zustand";
import { dotPath } from "zustand-dot";
import type { Frame } from "@/bindings";

/** Where the game's window is, for a pop out docked to it or laid over it. */
interface GameFrame {
  /** The game window's frame, or null while there's no game. */
  frame: Frame | null;
}

/** The game's window as a pop out last saw it. Not saved: it belongs to
 * the game that is running. */
export const useGameFrame = create<GameFrame>()(
  dotPath((): GameFrame => ({ frame: null })),
);
