/** Said over a preview the app couldn't draw. */
export function DrawFailed({ what }: { what: string }) {
  return (
    <p className="absolute inset-0 grid place-items-center p-4 text-center text-ink-muted text-sm">
      This {what} couldn't be drawn
    </p>
  );
}
