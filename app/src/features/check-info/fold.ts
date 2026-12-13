/** What the list puts on each row it draws: its index and size, which it
 * measures by. */
export type TrProps = React.ComponentPropsWithoutRef<"tr">;

/** A heading's fold: whether its rows are hidden, and what a click on its
 * name does (Option held folds every area). */
export interface Fold {
  folded: boolean;
  onFold: (every: boolean) => void;
}
