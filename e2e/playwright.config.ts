import { defineConfig } from "@playwright/test";

const port = Number(process.env.E2E_PORT ?? 3220);

/** WebGL2 on the processor, so that a machine without a graphics card draws the same. */
export const DRAWS = ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"];

export default defineConfig({
  testDir: ".",
  testMatch: "*.spec.ts",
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
  webServer: {
    // The page is built by `mise run check:browser`.
    command: `cargo run -q --locked -p hotwash_sheet -- ../target/sheet ${port}`,
    url: `http://127.0.0.1:${port}/`,
    timeout: 300_000,
    reuseExistingServer: false,
  },
});
