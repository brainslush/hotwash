import { chromium, expect, test } from "@playwright/test";
import { colours, onScreen, open } from "./sheet";

/** Where the sheet looks when it is not told. */
const SHEET: [number, number, number] = [1200, 1200, 1500];

test("both looks draw, with every character", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (message) => (message.type() === "error" || message.text().includes("deck")) && errors.push(message.text()));
  page.on("pageerror", (error) => errors.push(error.message));
  const looks = [];
  for (const look of ["dark", "game"]) {
    await open(page, `look=${look}&map=round`);
    looks.push(await colours(page));
    expect(looks.at(-1)!.count).toBeGreaterThan(200);
  }
  expect(looks[0].text).not.toBe(looks[1].text);
  expect(errors).toEqual([]);
});

test("a click names the thing", async ({ page }) => {
  await open(page, "map=round");
  // The second man of the first row, east, and a place between all things.
  const man = await onScreen(page, [520 + 4 * 71, 1750], SHEET);
  await page.locator("#map").click({ position: { x: man[0], y: man[1] } });
  await expect(page.locator("#clicked")).toHaveText("Man(4)");
  const free = await onScreen(page, [1200, 700], SHEET);
  await page.locator("#map").click({ position: { x: free[0], y: free[1] } });
  await expect(page.locator("#clicked")).toHaveText("nothing");
});

test("own symbols and signs are drawn", async ({ page }) => {
  // Men 100 to 107: two own symbols, one to three signs, strong, faint, four signs.
  const place = (man: number) => onScreen(page, [620 + (man - 100) * 150, 840], SHEET);
  for (const look of ["dark", "game"]) {
    await open(page, `look=${look}&map=round&things=no`);
    const spots: [number, number][] = [];
    for (const man of [100, 101]) spots.push(await place(man));
    const [x, y] = await place(107);
    spots.push([x + 21, y], [x + 34, y], [x + 47, y], [x + 60, y]);
    const { at: without } = await colours(page, spots);
    await open(page, `look=${look}&map=round`);
    const { at: with_ } = await colours(page, spots);
    // The fourth sign is one too many.
    expect(with_.map((colour, i) => colour.join() !== without[i].join())).toEqual([true, true, true, true, true, false]);
  }
  const [x, y] = await place(100);
  await page.locator("#map").click({ position: { x, y } });
  await expect(page.locator("#clicked")).toHaveText("Man(100)");
});

test("only pieces in view are loaded", async ({ page }) => {
  const asked = new Set<string>();
  page.on("request", (request) => {
    const piece = /\/(heights|shapes|rocks)\/[\d/]+/.exec(request.url());
    if (piece) asked.add(piece[0].slice(1));
  });
  // Under 1 m a pixel, over the border of two pieces of 1024 m.
  await open(page, "map=round&at=1024,500,400");
  expect([...asked].sort()).toEqual(["heights/0/0/0", "heights/0/1/0", "heights/2/0/0", "rocks/0/0", "rocks/1/0", "shapes/0/0/0", "shapes/0/1/0"]);
});

test("the map reaches its north-east corner", async ({ page }) => {
  // 520 samples of 7.5 m; the corner is in the middle of the screen.
  await open(page, "map=wide&things=no&at=3900,3900,400");
  const { width, height } = (await page.locator("#map").boundingBox())!;
  const { at } = await colours(page, [[width / 2 - 25, height / 2 + 25], [width / 2 + 25, height / 2 - 25]]);
  const [sea, beyond] = at;
  expect(sea[2]).toBeGreaterThan(sea[0] + 8);
  expect(beyond).toEqual([30, 32, 30]);
});

test("a piece that fails is asked again", async ({ page }) => {
  const asked: number[] = [];
  await page.route("**/shapes/0/1/0*", (route) => (asked.push(Date.now()) === 1 ? route.fulfill({ status: 500 }) : route.continue()));
  await open(page, "map=round&at=1024,500,400");
  await expect.poll(() => asked.length).toBe(2);
  expect(asked[1] - asked[0]).toBeGreaterThan(1900);
  await expect(page.locator("#progress")).toHaveText("complete");
});

test("a piece that keeps failing does not hide the others", async ({ page }) => {
  // The forest is in piece 0, 0, the failing one is beside it.
  const view = "map=round&things=no&at=1000,700,700";
  await open(page, view);
  const forest = await onScreen(page, [720, 760], [1000, 700, 700]);
  const { at: whole } = await colours(page, [forest]);
  await page.route("**/shapes/0/1/0*", (route) => route.fulfill({ status: 500 }));
  await page.goto(`/?${view}`);
  await expect(page.locator("#progress")).toHaveText("1 missing");
  await expect.poll(async () => (await colours(page, [forest])).at).toEqual(whole);
});

test("a map that gets its size later looks where it was told", async ({ page }) => {
  const asked = new Set<string>();
  page.on("request", (request) => {
    const piece = /\/heights\/[\d/]+/.exec(request.url());
    if (piece) asked.add(piece[0]);
  });
  await page.route("/?*", async (route) => {
    const reply = await route.fetch();
    await route.fulfill({ response: reply, body: (await reply.text()).replace("</style>", "#map { display: none; } </style>") });
  });
  await page.goto("/?map=round&at=1024,500,400");
  await expect(page.locator("#note")).toHaveText("may differ");
  await page.addStyleTag({ content: "#map { display: block !important; }" });
  await expect.poll(() => [...asked].sort()).toEqual(["/heights/0/0/0", "/heights/0/1/0", "/heights/2/0/0"]);
});

test("no map shows the grid and the men", async ({ page }) => {
  await open(page, "map=none");
  await expect(page.locator("#note")).toHaveText("no map");
  const [x, y] = await onScreen(page, [1000, 700], SHEET);
  const { at, count } = await colours(page, [[x, y], [x + 20, y]]);
  expect(count).toBeGreaterThan(100);
  expect(at[0]).not.toEqual(at[1]);
});

test("without WebGL2 there is a message", async ({ page, baseURL }) => {
  await open(page, "map=round");
  await page.evaluate(() => document.querySelector("canvas")!.getContext("webgl2")!.getExtension("WEBGL_lose_context")!.loseContext());
  await expect(page.locator("#message")).toHaveText(/took the map away/);

  const browser = await chromium.launch({ args: ["--disable-gpu", "--disable-software-rasterizer", "--disable-3d-apis"] });
  const without = await browser.newPage({ baseURL });
  await without.goto("/?map=round");
  await expect(without.locator("#message")).toHaveText(/no WebGL2/);
  await browser.close();
});

test("a browser that fails to start the drawing gets a message", async ({ page }) => {
  await page.addInitScript(() => {
    // The first one only looks whether there is WebGL2.
    let asked = 0;
    const get = HTMLCanvasElement.prototype.getContext as (...all: unknown[]) => unknown;
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, ...all: unknown[]) {
      return all[0] === "webgl2" && asked++ > 0 ? null : get.apply(this, all);
    } as never;
  });
  await page.goto("/?map=round");
  await expect(page.locator("#message")).toHaveText(/took the map away/);
});
