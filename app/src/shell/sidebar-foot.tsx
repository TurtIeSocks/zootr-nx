import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { Wrench } from "lucide-react";
import { useEffect, useState } from "react";
import { TipButton } from "@/components/tip-button";
import { UpdateAlert, Version } from "@/features/update";
import { StatusRow } from "@/shell/status-row";
import { useDevTools } from "@/stores/config";
import { openDev } from "@/stores/shell";

/** The sidebar's foot: the update line when one is ready, the status row,
 * then the version, and the dev panel toggle with Developer Tools on. */
export function SidebarFoot() {
  return (
    <div className="flex shrink-0 flex-col gap-2 border-line border-t p-3">
      <UpdateAlert />
      <StatusRow />
      <div className="flex items-center gap-1.5">
        <Version />
        <DevToggle />
      </div>
    </div>
  );
}

/** The dev panel toggle, with Developer Tools on. It reads that setting,
 * so turning it on or off draws it alone. */
function DevToggle() {
  const devTools = useDevTools();

  return devTools && <DevPanelButton />;
}

/** How often to ask whether the dev window is open. */
const POLL_MS = 1000;

/** Whether the dev panel's window is open, which only it can close. */
function useDevOpen() {
  const [open, setOpen] = useState(false);

  useEffect(() => {
    const ask = () =>
      WebviewWindow.getByLabel("dev").then(
        (w) => setOpen(w !== null),
        () => setOpen(false),
      );
    void ask();
    const timer = setInterval(() => void ask(), POLL_MS);
    return () => clearInterval(timer);
  }, []);

  return open;
}

/** Opens the dev panel, tinted while its window is open. */
function DevPanelButton() {
  const open = useDevOpen();

  return (
    <TipButton
      label="Dev panel"
      variant="ghost"
      tip={open ? "Dev panel: open" : "Dev panel"}
      pressed={open}
      className="aria-pressed:bg-primary-soft aria-pressed:text-primary-ink"
      onClick={openDev}
    >
      <Wrench />
    </TipButton>
  );
}
