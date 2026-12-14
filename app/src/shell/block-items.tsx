import { Globe } from "lucide-react";
import type { Block } from "@/lib/nav";
import { EntryItem } from "@/shell/entry-item";

/** A block of the sidebar, with its title. */
export function BlockItems({ block }: { block: Block }) {
  return (
    <div className="mt-4 first:mt-0">
      {block.title && (
        <p className="type-overline flex items-center gap-1.5 px-2 pb-1.5">
          {block.global && <Globe aria-hidden className="size-3" />}
          {block.title}
        </p>
      )}
      {block.entries.map((e) => (
        <EntryItem
          key={typeof e === "string" ? e : "tab" in e ? e.tab : e.section}
          entry={e}
        />
      ))}
    </div>
  );
}
