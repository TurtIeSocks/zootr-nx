import { SearchInput } from "@/components/search-input";
import type { OverviewPlace } from "@/stores/moments-play";
import { useShell } from "@/stores/shell";

/** The build overview's search. Subscribes to the query. */
export function OverviewSearch({ spot }: { spot: OverviewPlace }) {
  const query = useShell(
    (s) => s.play?.generate?.overview?.[spot]?.query ?? "",
  );

  return (
    <SearchInput
      label="Search Settings"
      boxClassName="w-[260px] max-w-full"
      value={query}
      onChange={(q) =>
        useShell.setPath(`play.generate.overview.${spot}.query`, q)
      }
    />
  );
}
