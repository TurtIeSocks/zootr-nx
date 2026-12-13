import { Places } from "./places"; // expect-error

export * from "./all"; // expect-error
export { Other } from "./other"; // expect-error
export { WarpTab } from "./warp-tab";
export { Deep } from "./shared/deep"; // expect-error
export { Far } from "@/routes/dev/far"; // expect-error
export const local = 1; // expect-error
