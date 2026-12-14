/** Props for {@link RequestProbe}. */
export interface RequestProbeProps {
  /** The hook the probe reads. */
  useValue: () => unknown;
  /** Called on every draw. */
  onDraw: () => void;
}

/** Reads one request hook and reports each of its draws, so a test can see
 * what redraws a component for what. */
export function RequestProbe({ useValue, onDraw }: RequestProbeProps) {
  onDraw();

  return <span>{String(useValue())}</span>;
}
