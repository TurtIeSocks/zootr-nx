export function Pass({ size }: { size: "sm" }) {
  return (
    <>
      <GhostIconButton title="One fewer" />
      <Button variant="secondary" size="sm" />
      <Button variant="ghost" size={size} />
      <Button variant="ghost" size="icon" />
    </>
  );
}
