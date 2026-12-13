/** A pie slice from `from` to `to`, as fractions of the turn. A whole turn
 * is two halves, since an arc can't end where it starts. */
export function arc(x: number, z: number, r: number, from: number, to: number) {
  if (to - from >= 1) {
    return `M ${x} ${z - r} A ${r} ${r} 0 1 1 ${x} ${z + r} A ${r} ${r} 0 1 1 ${x} ${z - r} Z`;
  }
  const at = (t: number) => {
    const a = t * 2 * Math.PI;
    return `${x + r * Math.sin(a)} ${z - r * Math.cos(a)}`;
  };
  const large = to - from > 0.5 ? 1 : 0;
  return `M ${x} ${z} L ${at(from)} A ${r} ${r} 0 ${large} 1 ${at(to)} Z`;
}
