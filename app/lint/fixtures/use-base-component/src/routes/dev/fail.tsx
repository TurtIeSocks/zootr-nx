export function Fail() {
  return (
    <>
      <Button size="icon-xs" variant="ghost" aria-label="One fewer"> {/* expect-error */}
        <Minus />
      </Button>
      <Button variant={"ghost"} size="sm" /> {/* expect-error */}
    </>
  );
}
