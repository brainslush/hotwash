// What the page may cost (AGENTS.md: a change that breaks a budget is not done). The run is 3 hours
// long with 150 men, the map is 31 km wide.
import { expect, type Page } from "@playwright/test";
import { FULL_SIZE } from "./playwright.config";
import { clock, MAP, settled, test, timeline } from "./viewer";

const MB = 1_000_000;
/** Within an hour in which there is fighting. */
const RUN = "/run/long?t=0:32:00";

test.use({ baseURL: FULL_SIZE, viewport: { width: 1400, height: 900 } });
test.describe.configure({ mode: "serial" });

/** Counts the bytes on the wire by path, headers included. */
async function count(page: Page): Promise<(path: RegExp) => number> {
  const devtools = await page.context().newCDPSession(page);
  await devtools.send("Network.enable");
  const paths = new Map<string, string>();
  const bytes = new Map<string, number>();
  devtools.on("Network.requestWillBeSent", ({ requestId, request }) => paths.set(requestId, new URL(request.url).pathname));
  devtools.on("Network.loadingFinished", ({ requestId, encodedDataLength }) => bytes.set(requestId, encodedDataLength));
  return (path) => {
    const all = [...bytes].filter(([id]) => path.test(paths.get(id) ?? ""));
    return all.reduce((sum, [, one]) => sum + one, 0);
  };
}

/** Holds a number to its budget, and says it for docs/results. */
function hold(what: string, is: number, most: number, unit: string) {
  console.log(`budget: ${what}: ${is.toFixed(2)} of ${most} ${unit}`);
  expect(is, what).toBeGreaterThan(0);
  expect(is, what).toBeLessThanOrEqual(most);
}

test("program and map of the first view", async ({ page }) => {
  const bytes = await count(page);
  await page.goto(RUN);
  await settled(page);
  hold("map of the first view", bytes(/^\/api\/maps\//) / MB, 1.5, "MB");
  hold("program and drawing library", bytes(/\.(js|wasm)$/) / MB, 1.3, "MB");
});

test("a jump on a slow line", async ({ page }) => {
  await page.goto(RUN);
  await settled(page);
  const devtools = await page.context().newCDPSession(page);
  await devtools.send("Network.enable");
  const bytesPerSecond = 1_600_000 / 8;
  await devtools.send("Network.emulateNetworkConditions", {
    offline: false,
    latency: 150,
    downloadThroughput: bytesPerSecond,
    uploadThroughput: bytesPerSecond,
  });
  const box = (await timeline(page).boundingBox())!;
  const shows = async () => Number(await page.locator(MAP).getAttribute("data-shows"));
  // An hour on: from 0:32 to 1:32 of 3:00.
  await page.mouse.move(box.x + 12 + ((box.width - 24) * 92) / 180, box.y + box.height / 2);
  const from = Date.now();
  await page.mouse.down();
  await page.mouse.up();
  // The men come first, the shots after them.
  await expect.poll(shows, { intervals: [20] }).toBeGreaterThan(90 * 60_000);
  const men = (Date.now() - from) / 1000;
  await expect(page.getByTestId("wait")).toHaveText("");
  console.log(`budget: with all shots after ${((Date.now() - from) / 1000).toFixed(2)} s`);
  await expect(clock(page)).toHaveText(/^1:3\d:/);
  hold("the men of a jump of an hour", men, 2, "s");
});

test("the page's own work", async ({ page }) => {
  await page.goto(RUN);
  await settled(page);
  await page.getByRole("button", { name: "Play" }).click();
  const map = page.locator(MAP);
  const medians: number[] = [];
  let before = await map.getAttribute("data-took");
  while (medians.length < 3) {
    await expect.poll(() => map.getAttribute("data-took")).not.toBe(before);
    before = await map.getAttribute("data-took");
    medians.push(Number(before!.split(" ")[0]));
    console.log(`budget: median and longest: ${before} ms`);
  }
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
  hold("work for a picture", medians.sort((a, b) => a - b)[1], 4, "ms");
});
