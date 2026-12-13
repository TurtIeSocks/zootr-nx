import { useState } from "react";
import type { DevNear } from "@/bindings";
import { Tip } from "@/components/tip";
import { area } from "@/routes/dev/areas";
import { Activity } from "@/routes/dev/activity";
import { WarpTab } from "@/routes/dev/warp-tab";
import { StarRow } from "@/routes/dev/shared/stars";
import { Deep } from "@/routes/dev/shared/rows/deep";
import { AgePicker } from "@/routes/dev/header/age-picker";
import { useBar } from "@/features/window-frame";
import { cn } from "@/lib/utils";
import { rows } from "@/lib/checks/rows";
import { useDev } from "@/stores/dev";
import { TREE } from "@/tree";
import { ModeList } from "./mode-list";
import { openTab } from "../nav";
import { Places } from "@/routes/dev/warp-tab/places"; // expect-error
import { padDriven } from "@/features/window-frame/pad"; // expect-error
import { Row } from "@/routes/play/shared/row"; // expect-error
import { Sidebar } from "@/shell/sidebar"; // expect-error
import { Inner } from "../warp-tab/places"; // expect-error
import { Header } from "@/routes/dev/header"; // expect-error
import { Dev } from "@/routes/dev"; // expect-error
import { Self } from "."; // expect-error
export { Late } from "@/features/map-view/panel/late"; // expect-error
