import { Check, X } from "lucide-react";
import type { ReactNode } from "react";
import { Card } from "@/components/card";

const code = (text: string) => (
  <code className="type-mono rounded-xs bg-surface-sunken px-1 text-[12px]">
    {text}
  </code>
);

/** What each kind of change a mod makes does, and whether it works. */
const CHANGES: { name: string; works: boolean; about: ReactNode }[] = [
  {
    name: "Models & animations",
    works: true,
    about: "Whole files: the highest copy wins",
  },
  {
    name: "Textures",
    works: true,
    about: "Whole files. Colors repaint on top",
  },
  { name: "Sounds", works: true, about: "Whole files. Audio applies on top" },
  {
    name: "Text",
    works: true,
    about: "Merged line by line, with the seed's own lines kept",
  },
  {
    name: "Packs & interface",
    works: true,
    about: "Merged file by file, so two mods can share a pack",
  },
  {
    name: "Code patches",
    works: false,
    about: (
      <>Not applied. A mod that needs its {code("exefs")} may not work fully</>
    ),
  },
];

/** How to pick a mod, and what each kind of change does. */
export function ModsHelp() {
  return (
    <Card
      title="What a mod can change"
      description={
        <>
          Pick the mod's folder (the one holding {code("romfs")}) or the{" "}
          {code("romfs")} folder itself.
        </>
      }
    >
      <ul className="grid grid-cols-1 gap-x-6 gap-y-3 px-4 pt-2 pb-3 sm:grid-cols-2 lg:grid-cols-3">
        {CHANGES.map(({ name, works, about }) => {
          const Icon = works ? Check : X;
          return (
            <li key={name} className="flex gap-2.5">
              <Icon
                aria-label={works ? "Works" : "Not applied"}
                className="mt-0.5 size-4 shrink-0 text-ink-muted"
              />
              <div className="text-[13px] leading-[18px]">
                <div className="font-medium">{name}</div>
                <div className="text-ink-muted">{about}</div>
              </div>
            </li>
          );
        })}
      </ul>
      <p className="px-4 pb-4 text-[13px] text-ink-muted">
        No size table needed: zootr sizes each file a mod adds. Links, and files
        outside the game's folders, are refused.
      </p>
    </Card>
  );
}
