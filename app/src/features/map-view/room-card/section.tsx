import type { ReactNode } from "react";

/** Props for {@link Section}. */
interface SectionProps {
  name: string;
  /** Said in place of the list when it's empty. */
  none?: string;
  children?: ReactNode;
}

/** One of the card's lists, headed. */
export function Section({ name, none, children }: SectionProps) {
  return (
    <section className="mt-2 border-line border-t pt-1.5">
      <h3 className="font-medium text-xs">{name}</h3>
      <ul>
        {children}
        {none && <li className="mt-1 text-ink-faint text-xs">{none}</li>}
      </ul>
    </section>
  );
}
