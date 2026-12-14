import { Search } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { SearchInput } from "@/components/search-input";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { useUi } from "@/stores/ui";

/** Whether a key press types into a field, where "/" is only a slash. */
const typing = (target: EventTarget | null) =>
  target instanceof HTMLElement &&
  (target.isContentEditable ||
    ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName));

/** The search over areas and check names: a button by the help until a
 * click or "/" opens it, so it doesn't sit under the window's own search.
 * It stays open while it holds text. Escape clears and closes it. */
export function Query() {
  const [query, setQuery] = useUi.usePath("checks.query");

  const [opened, setOpened] = useState(false);

  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "/" || e.metaKey || e.ctrlKey || e.altKey) return;
      if (typing(e.target)) return;
      e.preventDefault();
      setOpened(true);
      input.current?.focus();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  useEffect(() => {
    if (opened) input.current?.focus();
  }, [opened]);

  if (!opened && query === "")
    return (
      <Tip tip="Search checks (/)">
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="Search checks"
          onClick={() => setOpened(true)}
        >
          <Search />
        </Button>
      </Tip>
    );

  return (
    <SearchInput
      ref={input}
      label="Filter checks"
      boxClassName="w-64 min-w-40 shrink"
      className="h-7"
      value={query}
      onChange={setQuery}
      onBlur={() => setOpened(false)}
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        setQuery("");
        setOpened(false);
      }}
    />
  );
}
