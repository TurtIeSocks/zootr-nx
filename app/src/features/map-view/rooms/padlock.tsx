/** Props for {@link Padlock}. */
interface PadlockProps {
  /** Its middle. */
  x: number;
  z: number;
  r: number;
}

/** A padlock in the colour around it. */
export function Padlock({ x, z, r }: PadlockProps) {
  const s = r * 0.9;

  return (
    <>
      <path
        d={`M${x - s * 0.55} ${z - s * 0.1}v${-s * 0.35}a${s * 0.55} ${s * 0.55} 0 0 1 ${s * 1.1} 0v${s * 0.35}`}
        fill="none"
        stroke="currentColor"
        strokeWidth={r * 0.22}
      />
      <rect
        x={x - s * 0.8}
        y={z - s * 0.1}
        width={s * 1.6}
        height={s * 1.1}
        rx={s * 0.15}
        fill="currentColor"
        stroke="var(--color-surface)"
        strokeWidth={r * 0.12}
      />
    </>
  );
}
