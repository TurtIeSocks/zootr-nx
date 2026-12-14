import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import type { Section } from "@/lib/nav";
import { DraftDot } from "@/shell/draft-dot";
import { NavItem } from "@/shell/nav-item";
import { useRoute } from "@/stores/route";
import { openSettings, pageKey } from "@/stores/shell";

/** Props for {@link SectionItem}. */
interface SectionItemProps {
  section: Section;
  label: string;
  icon: LucideIcon;
  children?: ReactNode;
}

/** A Settings page, current when it's the one showing. */
export function SectionItem({
  section,
  label,
  icon,
  children,
}: SectionItemProps) {
  const tab = useRoute((s) => s.tab);
  const current = useRoute((s) => s.section);

  return (
    <NavItem
      icon={icon}
      label={label}
      current={tab === "Settings" && current === section}
      onClick={() => openSettings(section)}
    >
      {children}
      <DraftDot page={pageKey("Settings", section)} />
    </NavItem>
  );
}
