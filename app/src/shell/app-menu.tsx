import { openUrl } from "@tauri-apps/plugin-opener";
import { Bug, ChevronDown, Code, Newspaper, SunMoon } from "lucide-react";
import { useEffect, useState } from "react";
import { ThemeSwitch } from "@/components/theme-toggle";
import { Badge } from "@/components/ui/badge";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { Changelog, useNewer } from "@/features/update";
import { RELEASES_REPO } from "@/lib/release";
import { CheckItem } from "@/shell/check-item";
import { Item } from "@/shell/item";
import { Restart } from "@/shell/restart";
import { Wordmark } from "@/shell/wordmark";
import { reportBug } from "@/stores/report";
import { useShell } from "@/stores/shell";
import { useUpdate } from "@/stores/update";

/** The wordmark as the app's menu: updates and what's new, the theme, a
 * bug report and the source. A ready update dots it. */
export function AppMenu() {
  // What's new closes with the menu.
  useEffect(
    () => () => useShell.setPath("settings.menu.changelog", undefined),
    [],
  );

  return (
    <>
      <MenuPopover />
      <WhatsNew />
    </>
  );
}

/** What's new, as the menu opens it. Subscribes to whether it's open. */
function WhatsNew() {
  const open = useShell((s) => s.settings?.menu?.changelog ?? false);

  return (
    <Changelog
      open={open}
      onOpenChange={(next) => useShell.setPath("settings.menu.changelog", next)}
    />
  );
}

/** The wordmark button and the popover of the menu's items. */
function MenuPopover() {
  const [open, setOpen] = useState(false);

  const close = () => setOpen(false);

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <button
          type="button"
          className="relative inline-flex h-7 cursor-pointer items-center gap-0.5 rounded-sm pr-1 pl-2 transition-colors duration-(--duration-fast) ease-out hover:bg-sidebar-hover data-[state=open]:bg-sidebar-hover"
        >
          <Wordmark />
          <ChevronDown aria-hidden className="size-3.5 text-ink-faint" />
          <UpdateDot />
        </button>
      </PopoverTrigger>
      <PopoverContent align="start" sideOffset={6} className="w-66 p-1">
        <Head />
        <Rule />
        <Restart close={close} />
        <Item
          icon={<Newspaper aria-hidden />}
          onClick={() => {
            close();
            useShell.setPath("settings.menu.changelog", true);
          }}
        >
          What's new
        </Item>
        <CheckItem />
        <Rule />
        <div className="flex items-center gap-2 py-1 pr-1 pl-2 text-[13px]">
          <SunMoon aria-hidden className="size-4 text-ink-muted" />
          Theme
          <div className="ml-auto">
            <ThemeSwitch />
          </div>
        </div>
        <Rule />
        <Item
          icon={<Bug aria-hidden />}
          external
          onClick={() => {
            close();
            reportBug();
          }}
        >
          Report a bug
        </Item>
        <Item
          icon={<Code aria-hidden />}
          external
          onClick={() => {
            close();
            void openUrl(`https://github.com/${RELEASES_REPO}`);
          }}
        >
          Source on GitHub
        </Item>
      </PopoverContent>
    </Popover>
  );
}

/** The dot on the wordmark while an update is ready. It reads the newer
 * release, so one arriving draws it alone. */
function UpdateDot() {
  const release = useNewer();

  return (
    release && (
      <span
        role="img"
        aria-label="Update ready"
        className="absolute top-1 right-0.5 size-[7px] rounded-full bg-primary ring-2 ring-sidebar"
      />
    )
  );
}

/** The menu's head: the build, and the update waiting. */
function Head() {
  return (
    <div className="flex items-center gap-2.5 px-2 pt-2 pb-2.5">
      <div>
        <Wordmark className="text-[15px]" />
        <Build />
      </div>
      <ReadyBadge />
    </div>
  );
}

/** The version and commit this build says it is. */
function Build() {
  const current = useUpdate((s) => s.current);
  const commit = useUpdate((s) => s.commit);

  const build = [current && `v${current}`, commit].filter(Boolean).join(" · ");

  return (
    <small className="mt-0.5 block font-mono text-[11.5px] text-ink-faint">
      {build}
    </small>
  );
}

/** The badge naming the update waiting, when one is. */
function ReadyBadge() {
  const release = useNewer();

  return (
    release && (
      <Badge variant="green" className="ml-auto">
        v{release.version} ready
      </Badge>
    )
  );
}

const Rule = () => <div className="-mx-1 my-1 h-px bg-line" />;
