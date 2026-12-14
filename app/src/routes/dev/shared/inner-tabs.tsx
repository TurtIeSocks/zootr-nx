import { Segmented } from "@/components/ui/segmented";
import { type Ui, useUi } from "@/stores/ui";

/** The tabs inside a dev tab, by where each keeps the open one. */
interface Inner {
  "dev.actors.tab": Ui["dev"]["actors"]["tab"];
  "dev.teleport.tab": Ui["dev"]["teleport"]["tab"];
}

/** Props for {@link InnerTabs}: a path and the tabs it can hold. */
type InnerTabsProps = {
  [P in keyof Inner]: {
    path: P;
    options: readonly { id: Inner[P]; label: string }[];
  };
}[keyof Inner] & { label: string };

/** Picks the tab open inside a dev tab, kept at `path`. */
export function InnerTabs({ label, path, options }: InnerTabsProps) {
  const [tab, setTab] = useUi.usePath(path);

  return (
    <Segmented<{ id: Inner[keyof Inner]; label: string }>
      aria-label={label}
      full
      options={options}
      value={tab}
      onValueChange={setTab}
    />
  );
}
