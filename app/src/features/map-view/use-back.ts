import { useEffect } from "react";

/** Whether `e` is a back gesture: a mouse's back button, the keyboard's
 * Back key, or ⌘[ and Alt ← outside a text field. */
function isBack(e: MouseEvent | KeyboardEvent) {
  if (e instanceof MouseEvent) return e.button === 3;
  if (e.key === "BrowserBack") return true;
  const typing =
    e.target instanceof HTMLElement && e.target.closest("input, textarea");
  return (
    !typing &&
    ((e.metaKey && e.key === "[") || (e.altKey && e.key === "ArrowLeft"))
  );
}

/** Calls `onBack` on a back gesture anywhere in the window, while given. */
export function useBack(onBack: (() => void) | undefined) {
  useEffect(() => {
    if (!onBack) return;
    const listen = (e: MouseEvent | KeyboardEvent) => {
      if (!isBack(e)) return;
      e.preventDefault();
      onBack();
    };
    window.addEventListener("mouseup", listen);
    window.addEventListener("keydown", listen);
    return () => {
      window.removeEventListener("mouseup", listen);
      window.removeEventListener("keydown", listen);
    };
  }, [onBack]);
}
