import type { ReactNode } from "react";
import { PanelPage } from "@/components/page-header";
import { RequestProvider } from "@/lib/request-provider";

/** Props for {@link LogPage}. */
interface LogPageProps {
  /** What the log is reading, at the bar's start. */
  note: ReactNode;
  /** Its tools, at the bar's end. */
  tools: ReactNode;
  children: ReactNode;
}

/** A log's page: one panel, what it reads and its tools along the top,
 * every request under it shared. */
export function LogPage({ note, tools, children }: LogPageProps) {
  return (
    <RequestProvider>
      <PanelPage
        bar={
          <>
            {note}
            <div className="ml-auto flex items-center gap-2">{tools}</div>
          </>
        }
      >
        {children}
      </PanelPage>
    </RequestProvider>
  );
}
