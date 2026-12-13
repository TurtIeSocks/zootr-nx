import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ArrowUpRight,
  Bug,
  ChevronDown,
  Code,
  Download,
  Newspaper,
  RefreshCw,
  SunMoon,
} from "lucide-react";
import { type ComponentProps, type ReactNode, useState } from "react";
import { ThemeSwitch } from "@/components/theme-toggle";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { Changelog, useCheck, useNewer, useRestart } from "@/features/update";
import { CLOSE_GAME } from "@/lib/config";
import { ago } from "@/lib/format";
import { RELEASES_REPO, type Release } from "@/lib/release";
import { cn } from "@/lib/utils";
import { reportBug } from "@/stores/report";
import { useSeeds } from "@/stores/seeds";
import { useUpdate } from "@/stores/update";

/** The app's name, set in its display face. */
const Wordmark = ({ className }: { className?: string }) => (
  <span className={cn("type-display-sm text-ink", className)}>
    zootr<span className="text-primary-ink">-nx</span>
  </span>
);

/** Props for {@link Item}. */
interface ItemProps extends Omit<ComponentProps<"button">, "children"> {
  icon: ReactNode;
  /** Said at the trailing edge. */
  hint?: string;
  /** Leaves the app, which an arrow says. */
  external?: boolean;
  /** Why it can't act now: it stays hoverable and its click does nothing. */
  why?: ReactNode;
  children: string;
}

/** One line of the menu. */
function Item({
  icon,
  hint,
  external,
  why,
  onClick,
  children,
  ...props
}: ItemProps) {
  const blocked = why != null && why !== false && why !== "";
  return (
    <Tip tip={blocked ? why : null}>
      <button
        type="button"
        aria-disabled={blocked || undefined}
        onClick={blocked ? undefined : onClick}
        className="flex h-[30px] w-full cursor-pointer items-center gap-2 rounded-sm px-2 text-left text-[13px] text-ink transition-colors duration-(--duration-fast) ease-out hover:bg-surface-hover aria-disabled:cursor-not-allowed aria-disabled:opacity-45 [&>svg]:size-4 [&>svg]:shrink-0 [&>svg]:text-ink-muted"
        {...props}
      >
        {icon}
        {children}
        {hint && <span className="ml-auto text-ink-faint text-xs">{hint}</span>}
        {external && (
          <ArrowUpRight
            aria-hidden
            className="ml-auto size-3! text-ink-faint!"
          />
        )}
      </button>
    </Tip>
  );
}

const Rule = () => <div className="-mx-1 my-1 h-px bg-line" />;

/** The first line when an update is ready. */
function Restart({ release, close }: { release: Release; close: () => void }) {
  const go = useRestart(release.version);
  const update = useUpdate((s) => s.installable);
  const progress = useUpdate((s) => s.progress);
  const running = useSeeds((s) => s.running);
  if (!update) return null;
  return (
    <Item
      icon={<Download aria-hidden />}
      hint={progress ? "Installing…" : `v${release.version}`}
      why={progress ? "Installing" : running && CLOSE_GAME}
      onClick={() => {
        void go();
        close();
      }}
    >
      Restart to update
    </Item>
  );
}

/** Checks now, and says when it last did, or what it found. */
function CheckItem() {
  const checked = useUpdate((s) => s.checked);
  const { checking, said, run } = useCheck();
  return (
    <Item
      icon={
        <RefreshCw aria-hidden className={cn(checking && "animate-spin")} />
      }
      hint={
        checking ? "Checking…" : (said ?? (checked ? ago(checked) : undefined))
      }
      why={checking && "Checking"}
      onClick={() => void run()}
    >
      Check for updates
    </Item>
  );
}

/** The menu's head: the build, and the update waiting. */
function Head({ release }: { release: Release | null }) {
  const current = useUpdate((s) => s.current);
  const commit = useUpdate((s) => s.commit);
  const build = [current && `v${current}`, commit].filter(Boolean).join(" · ");
  return (
    <div className="flex items-center gap-2.5 px-2 pt-2 pb-2.5">
      <div>
        <Wordmark className="text-[15px]" />
        <small className="mt-0.5 block font-mono text-[11.5px] text-ink-faint">
          {build}
        </small>
      </div>
      {release && (
        <Badge variant="green" className="ml-auto">
          v{release.version} ready
        </Badge>
      )}
    </div>
  );
}

/** The wordmark as the app's menu: updates and what's new, the theme, a
 * bug report and the source. A ready update dots it. */
export function AppMenu() {
  const [open, setOpen] = useState(false);
  const [changelog, setChangelog] = useState(false);
  const release = useNewer();
  const close = () => setOpen(false);
  return (
    <>
      <Popover open={open} onOpenChange={setOpen}>
        <PopoverTrigger asChild>
          <button
            type="button"
            className="relative inline-flex h-7 cursor-pointer items-center gap-0.5 rounded-sm pr-1 pl-2 transition-colors duration-(--duration-fast) ease-out hover:bg-sidebar-hover data-[state=open]:bg-sidebar-hover"
          >
            <Wordmark />
            <ChevronDown aria-hidden className="size-3.5 text-ink-faint" />
            {release && (
              <span
                role="img"
                aria-label="Update ready"
                className="absolute top-1 right-0.5 size-[7px] rounded-full bg-primary ring-2 ring-sidebar"
              />
            )}
          </button>
        </PopoverTrigger>
        <PopoverContent align="start" sideOffset={6} className="w-66 p-1">
          <Head release={release} />
          <Rule />
          {release && <Restart release={release} close={close} />}
          <Item
            icon={<Newspaper aria-hidden />}
            onClick={() => {
              close();
              setChangelog(true);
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
      <Changelog open={changelog} onOpenChange={setChangelog} />
    </>
  );
}
