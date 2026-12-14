/** Props for the seed dialogs. */
export interface SeedDialogProps {
  /** The run whose seed it makes. */
  id: string;
  open: boolean;
  onClose: () => void;
}
