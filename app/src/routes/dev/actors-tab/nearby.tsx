import { SearchInput } from "@/components/search-input";
import { SwitchField } from "@/components/toggle-field";
import { HiddenCard } from "@/routes/dev/actors-tab/hidden-card";
import { LiveList } from "@/routes/dev/actors-tab/live-list";
import { SortToggle } from "@/routes/dev/sort-toggle";
import { useDev } from "@/stores/dev";

export function Nearby() {
  return (
    <>
      <HiddenCard />
      <div className="flex items-center gap-2">
        <LiveSearchInput />
        <SortToggle list="nearby" />
        <LiveFollowSwitch />
      </div>
      <LiveList />
    </>
  );
}

function LiveSearchInput() {
  const [query, setQuery] = useDev.usePath("live.query");

  return (
    <SearchInput
      label="Search live actors"
      placeholder="Search nearby actors"
      boxClassName="flex-1"
      value={query}
      onChange={setQuery}
    />
  );
}

function LiveFollowSwitch() {
  const [follow, setFollow] = useDev.usePath("live.follow");

  return (
    <SwitchField
      id="live-follow"
      label="Follow"
      labelClassName="text-xs"
      checked={follow}
      onChange={setFollow}
    />
  );
}
