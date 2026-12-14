import { act, render } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { useBusy, useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { RequestProbe } from "@/test/request-probe";

vi.mock("@/bindings", () => ({
  commands: { appLogWrite: () => Promise.resolve() },
}));

const draws = { run: 0, busy: 0 };
let run: ReturnType<typeof useRun> | undefined;

function useCaptureRun() {
  run = useRun();

  return "run";
}

/** Runs a request that stays running until the returned `finish`. */
async function start() {
  let finish = () => {};
  await act(async () => {
    void run?.(
      () =>
        new Promise<void>((resolve) => {
          finish = resolve;
        }),
    );
  });
  return () => act(async () => finish());
}

function setup() {
  draws.run = 0;
  draws.busy = 0;
  return render(
    <RequestProvider>
      <RequestProbe useValue={useCaptureRun} onDraw={() => draws.run++} />
      <RequestProbe useValue={useBusy} onDraw={() => draws.busy++} />
    </RequestProvider>,
  );
}

test("a component that only runs requests doesn't redraw while one runs", async () => {
  setup();
  const first = run;
  expect(draws.run).toBe(1);

  const finish = await start();
  await finish();

  expect(run).toBe(first);
  expect(draws.run).toBe(1);
});

test("a component that reads busy redraws as a request starts and ends", async () => {
  const view = setup();
  expect(view.container.textContent).toBe("runfalse");
  expect(draws.busy).toBe(1);

  const finish = await start();
  expect(view.container.textContent).toBe("runtrue");
  await finish();

  expect(view.container.textContent).toBe("runfalse");
  expect(draws.busy).toBe(3);
});
