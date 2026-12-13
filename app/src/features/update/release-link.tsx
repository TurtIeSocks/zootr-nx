import { openUrl } from "@tauri-apps/plugin-opener";
import { ArrowUpRight } from "lucide-react";

/** Props for {@link ReleaseLink}. */
export interface ReleaseLinkProps {
  href: string;
  children: string;
}

/** A link beside a release's name, opened in the browser. */
export function ReleaseLink({ href, children }: ReleaseLinkProps) {
  return (
    <a
      href={href}
      className="inline-flex items-center gap-0.5 hover:text-ink hover:underline"
      onClick={(e) => {
        e.preventDefault();
        void openUrl(href);
      }}
    >
      {children}
      <ArrowUpRight className="size-3" />
    </a>
  );
}
