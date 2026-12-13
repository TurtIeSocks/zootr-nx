// Both halves used.
function LiveFollowSwitch() {
  const [follow, setFollow] = useDev.usePath("live.follow");
  return <SwitchField checked={follow} onChange={setFollow} />;
}

// The path is handed in.
function SortToggle({ list }: { list: string }) {
  const [sort] = useUi.usePath(`dev.sort.${list}`);
  return <span>{sort}</span>;
}

function TabPicker({ path }: { path: Path }) {
  const [, setTab] = useUi.usePath(path);
  return <Segmented onValueChange={setTab} />;
}

// One half by its place, of a path handed in.
export const useCardSaved = (key: string) => useHeld.usePath(`kept.${key}`)[0];
