/** Props for {@link Glyph}. */
interface GlyphProps {
  /** An emoji. */
  glyph: string;
  /** Its middle. */
  x: number;
  y: number;
  /** Its font size. */
  size: number;
}

/** `glyph` alone in a picture of its own, two font sizes a side, drawn as
 * text would be. */
const picture = (glyph: string) =>
  `data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="-64 -64 128 128"><text font-size="64" text-anchor="middle" dominant-baseline="central">${glyph}</text></svg>`,
  )}`;

/** An emoji on the map, as a picture and not as text: WebKit lays every
 * text on an SVG out again each time its view moves, and looks an emoji's
 * font up each time, which with a hundred marks halved the frame rate. */
export function Glyph({ glyph, x, y, size }: GlyphProps) {
  return (
    <image
      data-glyph={glyph}
      href={picture(glyph)}
      x={x - size}
      y={y - size}
      width={size * 2}
      height={size * 2}
      // Wider than its emoji: the mark under it takes the pointer.
      className="pointer-events-none"
    />
  );
}
