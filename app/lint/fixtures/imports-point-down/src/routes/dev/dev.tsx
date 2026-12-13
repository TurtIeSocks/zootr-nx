import { Tip } from "@/components/tip";
import { GotArt } from "@/features/tracker";
import { cn } from "@/lib/utils";
import { Header } from "@/routes/dev/header";
import { useDev } from "@/stores/dev";
import { Activity } from "./activity";
import { App } from "@/app"; // expect-error
import { Tile } from "@/features/tracker/tile"; // expect-error
import { MapTab } from "@/routes/map"; // expect-error
import { Pins } from "../map/pins"; // expect-error
import { Sidebar } from "@/shell/sidebar"; // expect-error
