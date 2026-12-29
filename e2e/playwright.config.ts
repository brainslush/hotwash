import { defineConfig } from "@playwright/test";

const port = Number(process.env.E2E_PORT ?? 3220);

/** Where the viewer is, over the made-up fight and its map. */
export const VIEWER = `http://127.0.0.1:${port + 2}`;

/** WebGL2 on the processor, so that a machine without a graphics card draws the same. */
export const DRAWS = ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"];

/** Where it is over a run and a map of full size. */
export const FULL_SIZE = `http://127.0.0.1:${port + 3}`;

export default defineConfig({
  testDir: ".",
  // The budgets last and alone, so that nothing else takes the processor.
  projects: [
    { name: "checks", testMatch: "*.spec.ts", testIgnore: "budget.spec.ts" },
    { name: "budgets", testMatch: "budget.spec.ts", dependencies: ["checks"] },
  ],
  outputDir: "../target/e2e-results",
  reporter: "list",
  timeout: 60_000,
  expect: { timeout: 20_000 },
  workers: 2,
  use: {
    baseURL: `http://127.0.0.1:${port}`,
    browserName: "chromium",
    viewport: { width: 900, height: 700 },
    launchOptions: { args: DRAWS },
    trace: "retain-on-failure",
  },
  // The pages are built by `mise run check:browser`.
  webServer: [
    {
      command: `cargo run -q --locked -p hotwash_sheet -- ../target/sheet ${port}`,
      url: `http://127.0.0.1:${port}/`,
      timeout: 300_000,
      reuseExistingServer: false,
    },
    {
      command: `./viewer.sh ${VIEWER.replace("http://", "")}`,
      url: `${VIEWER}/`,
      timeout: 300_000,
      reuseExistingServer: false,
    },
    {
      command: `./budget.sh ${FULL_SIZE.replace("http://", "")}`,
      url: `${FULL_SIZE}/`,
      timeout: 600_000,
      reuseExistingServer: false,
    },
  ],
});
