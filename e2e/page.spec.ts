import { expect, type Locator, type Page } from "@playwright/test";
import { onScreen } from "./sheet";
import { clickAt, clock, fight, MAP, minutesAsked, NEAR, open, restAt, seen, settled, test, timeline } from "./viewer";

const NOT_LOADED = /Failed to load resource/;

test("a run is opened from the list and plays", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("link", { name: "made_up_fight" }).click();
  await settled(page);
  await expect(clock(page)).toHaveText("0:00:00/0:04:00");
  await page.getByRole("button", { name: "Play" }).click();
  await expect(clock(page)).toHaveText(/^0:00:[1-5]\d/);
  await page.getByRole("button", { name: "Pause" }).click();
  const stands = await clock(page).textContent();
  await page.waitForTimeout(700);
  expect(await clock(page).textContent()).toBe(stands);
  // Back leads to the list, not through the moments that were played.
  await page.goBack();
  await expect(page.getByRole("link", { name: "made_up_fight" })).toBeVisible();
});

test.describe("a run as it is recorded", () => {
  // It has no map.
  test.use({ caused: [/404/] });

  test("the map goes to the men once there are any", async ({ page, context }) => {
    // Nobody has been seen at the start of a real run.
    const at = (one: typeof page) => /at=(\d+),(\d+)/.exec(one.url())?.slice(1).map(Number);
    await page.goto("/run/late");
    await expect(page.getByText("There is no map of this terrain.")).toBeVisible();
    await page.waitForTimeout(1000);
    expect(at(page)).toBeUndefined();
    await page.keyboard.press("ArrowRight");
    await expect.poll(() => at(page)).toBeDefined();
    for (const metres of at(page)!) expect(metres).toBeGreaterThan(1000);

    // Not for a person who has moved it meanwhile.
    const other = await context.newPage();
    await other.goto("/run/late");
    await expect(other.locator(`${MAP} canvas`)).toBeVisible();
    const box = (await other.locator(MAP).boundingBox())!;
    await other.mouse.move(box.x + 300, box.y + 300);
    await other.mouse.down();
    await other.mouse.move(box.x + 250, box.y + 300, { steps: 5 });
    await other.mouse.up();
    await expect.poll(() => at(other)).toBeDefined();
    await other.keyboard.press("ArrowRight");
    await expect(clock(other)).toHaveText(/^0:00:05/);
    await other.waitForTimeout(1000);
    expect(at(other)![1]).toBeLessThan(500);
  });
});

test("names of places depend on the zoom", async ({ page }) => {
  // How many labels and how many places are named on the map.
  const named = async () => (await page.locator(MAP).getAttribute("data-names"))?.split(" ").map(Number);
  await open(page, fight(80));
  expect((await named())?.[1]).toBe(3);
  await open(page, "/run/fight?t=0:01:20&at=1200,1200&wide=6500");
  expect((await named())?.[1]).toBe(0);
});

test("a card tells about the thing under the mouse", async ({ page }) => {
  await open(page, fight(80, "&pick=man.2"));
  const card = page.getByTestId("card");
  await expect(card).toHaveCount(0);
  await restAt(page, [1120, 1300]);
  await expect(card).toHaveText(/Name\s*Anna\s*Group\s*Alpha\s*Health/);
  await expect(page.getByTestId("picked")).toContainText("Björn");
  await expect(page).toHaveURL(/pick=man\.2(&|$)/);
  await page.mouse.move(700, 60);
  await expect(card).toHaveCount(0);
  await page.waitForTimeout(600);
  await expect(card).toHaveCount(0);
});

test("a card keeps up with its thing and goes with it", async ({ page }) => {
  const card = page.getByTestId("card");
  await open(page, fight(88));
  await restAt(page, [1350, 1250]);
  await expect(card).toHaveText(/Egon.*Health\s*100 %/);
  await page.keyboard.press("ArrowRight");
  await expect(card).toHaveText(/Egon.*Health\s*dead/);
  await page.mouse.wheel(0, 200);
  await expect(card).toHaveCount(0);

  // He gets into a vehicle, which is somebody else.
  await open(page, fight(55));
  await restAt(page, [1040, 1150]);
  await expect(card).toContainText("Carl");
  await page.keyboard.press("ArrowRight");
  await expect(card).toHaveCount(0);
});

test("a card stays inside the map", async ({ page }) => {
  const view: [number, number, number] = [860, 1600, 700];
  await open(page, "/run/fight?t=0:01:20&at=860,1600&wide=700");
  await restAt(page, [1120, 1300], view);
  await expect(page.getByTestId("card")).toContainText("Anna");
  const map = (await page.locator(MAP).boundingBox())!;
  const card = (await page.getByTestId("card").boundingBox())!;
  expect(card.x).toBeGreaterThanOrEqual(map.x);
  expect(card.x + card.width).toBeLessThanOrEqual(map.x + map.width);
  expect(card.y + card.height).toBeLessThanOrEqual(map.y + map.height);
});

test("a copied link opens the same moment", async ({ page, context }) => {
  await open(page, fight(80));
  await page.getByRole("button", { name: "5 seconds forth" }).click();
  await clickAt(page, [1127, 1300]);
  await expect(page.getByTestId("picked")).toContainText("Anna");
  const box = (await page.locator(MAP).boundingBox())!;
  await page.mouse.move(box.x + 400, box.y + 60);
  await page.mouse.down();
  await page.mouse.move(box.x + 330, box.y + 100, { steps: 5 });
  // Held still, else the map glides on, on each machine to another part of a pixel, and thin lines differ.
  await page.waitForTimeout(300);
  await page.mouse.up();
  await page.getByLabel("Side").selectOption("west");
  await page.waitForTimeout(1500);
  await settled(page);
  expect(page.url()).toMatch(/pick=man\.1/);

  const other = await context.newPage();
  await open(other, page.url());
  await expect(clock(other)).toHaveText((await clock(page).textContent())!);
  await expect(other.getByLabel("Side")).toHaveValue("west");
  const facts = (one: typeof page) => one.getByTestId("picked").locator("dl").innerText();
  expect(await facts(other)).toBe(await facts(page));
  const places: [number, number][] = [];
  for (let i = 0; i < 20; i++) places.push([40 + ((i * 97) % (box.width - 80)), 60 + ((i * 61) % (box.height - 80))]);
  // The link has whole metres, so the other map may lie part of a pixel beside this one.
  const around = [-1, 0, 1].flatMap((dx) => [-1, 0, 1].map((dy) => [dx, dy]));
  const near = places.flatMap(([x, y]) => around.map(([dx, dy]): [number, number] => [x + dx, y + dy]));
  const others = (await seen(other, near)).at;
  for (const [i, colour] of (await seen(page, places)).at.entries()) {
    const off = others.slice(i * 9, i * 9 + 9).map((one) => Math.max(...one.map((part, k) => Math.abs(part - colour[k]))));
    expect(Math.min(...off), `at ${places[i]}`).toBeLessThanOrEqual(3);
  }
});

/** Markers slide and paths fade after the zoom, also while the time stands. */
test("a zoom while paused comes to rest", async ({ page }) => {
  await open(page, "/run/fight?t=0:03:00&at=1000,1100&wide=2500&pick=cluster.11");
  await expect(page).toHaveURL(/pick=man\.\d+,/);
  const map = page.locator(MAP);
  const before = await map.screenshot();
  const box = (await map.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, -400);
  await page.waitForTimeout(1500);
  await settled(page);
  const after = await map.screenshot();
  expect(after.equals(before)).toBe(false);
  await page.waitForTimeout(1000);
  expect((await map.screenshot()).equals(after)).toBe(true);
});

test.describe("squads that mix", () => {
  test("a marker of several squads picks its men, who stay picked", async ({ page }) => {
    const team = (t: string, at: string) => `/run/meet?t=${t}&at=${at}&wide=3500`;
    await open(page, team("0:11:40", "8000,13500"));
    await clickAt(page, [8000, 13500], [8000, 13500, 3500]);
    const panel = page.getByTestId("picked");
    await expect(panel).toContainText(/Squad 22\s*2 of 6 men, West/);
    await expect(panel).toContainText(/Squad 23\s*1 of 6 men, West/);
    await expect(page).toHaveURL(/pick=man\.\d+(,\d+){5}(&|$)/);
    const picked = /pick=[^&]+/.exec(page.url())![0];
    // They went to four teams.
    await open(page, `${team("0:25:00", "7500,13500")}&${picked}`);
    await expect(panel).toContainText(/Squad 22\s*2 of 6 men, West/);
  });
});

test("a kill in the panel goes five seconds before it", async ({ page }) => {
  await open(page, fight(100));
  await page.getByRole("button", { name: "Anna › Egon" }).click();
  await expect(clock(page)).toHaveText(/^0:01:25/);
  await expect(page.getByTestId("picked")).toContainText("Egon");
});

test("the story of a picked man", async ({ page }) => {
  await open(page, fight(126, "&pick=man.2"));
  const medical = page.getByTestId("medical");
  await expect(medical.getByRole("heading")).toHaveText("Medical");
  await expect(medical).toContainText("Now: unconscious, low blood, tourniquet on the left leg");
  await expect(medical).toContainText("Blood 4.1 l, pulse 118, 95/60 (2 s ago)");
  await expect(medical.getByRole("listitem")).toHaveText([
    "01:39 left leg, 2 wounds, worst: large velocity wound Dora, 5.56 mm",
    "01:40 unconscious",
    "01:48 tourniquet, left leg Anna",
    "01:54 morphine Anna",
    "01:58 bandage ×2, left leg Anna",
    "02:05 bandage broken off, body Anna",
  ]);
  await medical.getByRole("button", { name: "tourniquet" }).click();
  await expect(clock(page)).toHaveText(/^0:01:43/);
  await expect(page.getByTestId("picked")).toContainText("Björn");
  await expect(medical.getByRole("listitem")).toHaveCount(2);
  await expect(medical).toContainText("Now: unconscious, bleeding heavily");
});

test("the medical panel asks for one man", async ({ page }) => {
  const medical = page.getByTestId("medical");
  for (const pick of ["", "&pick=vehicle.8", "&pick=man.1,2"]) {
    await open(page, fight(126, pick));
    await expect(medical).toContainText("Pick one man to see what happened to him.");
    await expect(medical.getByRole("listitem")).toHaveCount(0);
  }
  await open(page, fight(126, "&pick=man.1"));
  await expect(medical).toContainText("Now: well");
  await expect(medical).toContainText("Nothing happened to him yet.");
});

test("a run without treatment says so", async ({ page }) => {
  await page.route("**/api/runs/fight", async (route) => {
    const reply = await route.fetch();
    const details = await reply.json();
    const old = (one: { name: string }) => (one.name === "ace" ? { ...one, version: "1.0" } : one);
    await route.fulfill({ response: reply, json: { ...details, plugins: details.plugins.map(old) } });
  });
  await open(page, fight(126, "&pick=man.2"));
  const medical = page.getByTestId("medical");
  await expect(medical).toContainText("Treatment was not recorded in this run.");
  await expect(medical.getByRole("listitem")).toHaveCount(2);
});

test("the arrows and buttons go five seconds", async ({ page }) => {
  await open(page, fight(80));
  await page.keyboard.press("ArrowRight");
  await expect(clock(page)).toHaveText(/^0:01:25/);
  await page.getByRole("button", { name: "5 seconds back" }).click();
  await expect(clock(page)).toHaveText(/^0:01:20/);
  // The map and the timeline have keys of their own.
  const picture = (await seen(page)).text;
  await page.locator(MAP).click({ position: { x: 300, y: 40 } });
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowLeft");
  await expect(clock(page)).toHaveText(/^0:01:20/);
  await page.waitForTimeout(500);
  expect((await seen(page)).text).toBe(picture);
  await timeline(page).focus();
  await page.keyboard.press("ArrowRight");
  await expect(clock(page)).toHaveText(/^0:01:25/);
  await page.keyboard.press("Space");
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
});

test("holding a button goes on until it is let go", async ({ page }) => {
  await open(page, fight(80));
  const forth = page.getByRole("button", { name: "5 seconds forth" });
  await forth.hover();
  await page.mouse.down();
  await expect(clock(page)).toHaveText(/^0:01:[45]/);
  // Another finger, that moved the map, does not end it.
  await page.evaluate(() => window.dispatchEvent(new PointerEvent("pointerup", { pointerId: 99 })));
  await expect(clock(page)).toHaveText(/^0:02:/, { timeout: 5000 });
  // Beside the button too.
  await page.mouse.move(400, 300);
  await page.mouse.up();
  const stands = await clock(page).textContent();
  await page.waitForTimeout(700);
  expect(await clock(page).textContent()).toBe(stands);
  await page.getByRole("button", { name: "5 seconds back" }).press("Enter");
  await forth.press("Enter");
  await expect(clock(page)).toHaveText(stands!);
  // Playing goes on after it.
  await page.getByRole("button", { name: "Play" }).click();
  await forth.click();
  const goes = await clock(page).textContent();
  await expect(clock(page)).not.toHaveText(goes!);
});

test("the keys still work after a choice with the mouse", async ({ page }) => {
  await open(page, fight(80));
  const speed = page.getByLabel("Speed");
  await speed.click();
  await speed.selectOption("20");
  await page.keyboard.press("ArrowRight");
  await expect(clock(page)).toHaveText(/^0:01:25/);
  await expect(speed).toHaveValue("20");
  // By the keyboard the choice keeps the focus.
  await speed.focus();
  await page.keyboard.press("ArrowDown");
  await expect(speed).toHaveValue("60");
  await expect(speed).toBeFocused();
});

test("dragging jumps when it rests", async ({ page }) => {
  await open(page, fight(239));
  const asked = minutesAsked(page);
  const box = (await timeline(page).boundingBox())!;
  const at = (share: number) => box.x + 12 + (box.width - 24) * share;
  await page.mouse.move(at(239 / 240), box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(at(0.05), box.y + box.height / 2, { steps: 12 });
  expect(asked).toEqual([]);
  await expect(clock(page)).toHaveText(/^0:00:1\d/);
  await expect.poll(() => asked[0]).toBe(0);
  await page.mouse.up();
  await expect(clock(page)).toHaveText(/^0:00:1\d/);
});

test.describe("minutes that do not come", () => {
  test.use({ caused: [NOT_LOADED] });

  test("a server that is gone is waited for", async ({ page }) => {
    const minute = /\/tables\/core\.s\/3/;
    await page.route(minute, (route) => route.abort());
    await open(page, fight(170));
    await page.getByRole("button", { name: "Play" }).click();
    await expect(page.getByTestId("wait")).toHaveText("The server does not answer. Trying again.");
    // At the start of the minute that is missing, or one picture into it.
    await expect(clock(page)).toHaveText(/^0:03:0[0-3]/);
    const stands = await clock(page).textContent();
    await page.waitForTimeout(700);
    expect(await clock(page).textContent()).toBe(stands);
    await page.unroute(minute);
    await expect(clock(page)).toHaveText(/^0:03:[1-5]/);
    await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
    await expect(page.getByTestId("wait")).toHaveText("");
  });
});

test.describe("a server that fails", () => {
  test.use({ caused: [NOT_LOADED] });
  const failure = {
    status: 500,
    contentType: "application/json",
    body: JSON.stringify({ error: "internal", message: "The server could not read this." }),
  };

  test("is asked again", async ({ page }) => {
    await page.route(/\/tables\/core\.s\/1/, (route) => route.fulfill(failure), { times: 1 });
    await page.route(/\/tables\/ace\.uncon/, (route) => route.fulfill(failure), { times: 1 });
    await open(page, fight(110, "&pick=man.2"));
    await expect(page.getByTestId("not-shown")).toHaveCount(0);
    await expect(page.getByTestId("picked")).toContainText("Unconscious since");
  });

  test("again and again costs only what it does not give", async ({ page }) => {
    await page.route(/\/tables\/ace\.uncon/, (route) => route.fulfill(failure));
    await page.goto(fight(110, "&pick=man.2"));
    await expect(page.getByTestId("not-shown")).toContainText("The server could not read this.");
    await expect(page.getByTestId("picked")).toContainText("Björn");
  });

  test("a table that a plugin can do without costs only that table", async ({ page }) => {
    await page.route(/\/tables\/core\.way/, (route) => route.fulfill(failure));
    await page.goto(fight(110, "&pick=man.2"));
    await expect(page.getByTestId("not-shown")).toContainText("core.way");
    await expect(page.getByTestId("picked")).toContainText("Björn");
  });
});

test("a slow minute keeps the last picture", async ({ page }) => {
  let go = () => {};
  const held = new Promise<void>((resolve) => (go = resolve));
  await page.route(/\/tables\/core\.s\/3/, async (route) => {
    await held;
    await route.continue();
  });
  await open(page, fight(20));
  const before = (await seen(page)).text;
  await timeline(page).focus();
  await page.keyboard.press("End");
  await expect(page.getByTestId("wait")).toHaveText("Loading");
  await expect(clock(page)).toHaveText(/^0:04:00/);
  expect((await seen(page)).text).toBe(before);
  go();
  await expect(page.getByTestId("wait")).toHaveText("");
  await expect.poll(async () => (await seen(page)).text).not.toBe(before);
});

for (const [name, viewport] of [
  ["a wide screen", { width: 900, height: 700 }],
  ["a phone", { width: 360, height: 740 }],
] as const) {
  test.describe(`loading on ${name}`, () => {
    test.use({ viewport, caused: [NOT_LOADED] });
    const boxes = async (page: Page) => [await page.locator(".map").boundingBox(), await timeline(page).boundingBox()];

    test("nothing moves", async ({ page }) => {
      let go = () => {};
      const held = new Promise<void>((resolve) => (go = resolve));
      await page.route(/\/tables\/core\.s\/3/, async (route) => {
        await held;
        await route.abort();
      });
      await open(page, fight(20));
      const before = await boxes(page);
      await timeline(page).focus();
      await page.keyboard.press("End");
      const wait = page.getByTestId("wait");
      await expect(wait).toHaveText("Loading");
      expect(await boxes(page)).toEqual(before);
      go();
      await expect(wait).toHaveText("The server does not answer. Trying again.");
      expect(await boxes(page)).toEqual(before);
      await page.unroute(/\/tables\/core\.s\/3/);
      await expect(wait).toHaveText("");
      expect(await boxes(page)).toEqual(before);
    });

    test("both messages can be read", async ({ page }) => {
      await page.route(/\/tables\/core\.s\//, (route) => route.abort());
      await page.route(/\/api\/maps\/[^/]+$/, (route) => route.abort());
      await page.goto(fight(80));
      const texts = [page.getByTestId("wait"), page.getByTestId("map-state")];
      await expect(texts[0]).toHaveText("The server does not answer. Trying again.");
      await expect(texts[1]).not.toBeEmpty();
      const areApart = async (parts: Locator[]) => {
        const all = await Promise.all(parts.map(async (one) => (await one.boundingBox())!));
        const map = (await page.locator(".map").boundingBox())!;
        for (const [i, a] of all.entries()) {
          expect(a.x).toBeGreaterThanOrEqual(map.x);
          expect(a.x + a.width).toBeLessThanOrEqual(map.x + map.width);
          expect(a.y).toBeGreaterThanOrEqual(map.y);
          expect(a.y + a.height).toBeLessThanOrEqual(map.y + map.height);
          for (const b of all.slice(0, i)) {
            const isApart = a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y;
            expect(isApart, JSON.stringify([a, b])).toBe(true);
          }
        }
      };
      if (viewport.width > 760) {
        await areApart(texts);
        return;
      }
      const button = page.getByTestId("open-panel");
      await areApart([...texts, button]);
      await button.click();
      await areApart([...texts, button, page.getByRole("complementary", { name: "Run" })]);
    });
  });
}

// Firefox puts a slider back to where the drag began when it takes the finger for scrolling.
// For a button that is held, that ends the holding.
test("a finger on the timeline or a button never scrolls", async ({ page }) => {
  await open(page, fight(20));
  const all = page.locator(".timeline, .bar-buttons button");
  const styles = await all.evaluateAll((all) => all.map((one) => getComputedStyle(one).touchAction));
  expect(styles).toEqual(["none", "none", "none", "none"]);
});

// Else holding a button of it on a phone selects the clock beside it.
test("the bar selects no text, the panel does", async ({ page }) => {
  await open(page, fight(110));
  const selects = (what: string) => page.locator(what).evaluate((one) => getComputedStyle(one).userSelect);
  expect(await selects(".bar")).toBe("none");
  // The kills are buttons, and yet their names can be copied.
  const copied = await page.locator(".side").evaluate((side) => {
    getSelection()!.selectAllChildren(side);
    return getSelection()!.toString();
  });
  const kill = page.locator(".side li button").first();
  expect(copied).toContain((await kill.innerText()).trim());
});

test("no WebGL2: timeline and kills work", async ({ page }) => {
  await page.addInitScript(() => {
    const context = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, kind: string, ...more: unknown[]) {
      return kind === "webgl2" ? null : Reflect.apply(context, this, [kind, ...more]);
    } as typeof context;
  });
  await page.goto(fight(100));
  await expect(page.getByTestId("map-state")).toHaveText("This browser cannot draw the map (WebGL2 is missing).");
  await page.getByRole("button", { name: "Anna › Egon" }).click();
  await expect(clock(page)).toHaveText(/^0:01:25/);
  await expect(page.getByTestId("picked")).toContainText("Egon");
  await page.getByRole("button", { name: "Play" }).click();
  await expect(clock(page)).toHaveText(/^0:01:[345]/);
});

test("a plugin that is off says why", async ({ page }) => {
  await page.route("**/api/runs/fight", async (route) => {
    const reply = await route.fetch();
    const details = await reply.json();
    const plugins = details.plugins.filter((plugin: { name: string }) => plugin.name !== "ace");
    await route.fulfill({ response: reply, json: { ...details, plugins } });
  });
  await open(page, fight(80));
  await expect(page.getByTestId("not-shown")).toContainText("ace: ");
  await expect(page.getByTestId("not-shown")).toContainText("ace.uncon");
  await clickAt(page, [1120, 1300]);
  await expect(page.getByTestId("picked")).toContainText("Anna");
});

test.describe("a table that is refused", () => {
  test.use({ caused: [NOT_LOADED] });

  test("turns off its plugin only", async ({ page }) => {
    const body = JSON.stringify({ error: "forbidden", message: "This is not for you." });
    await page.route("**/tables/ace.uncon*", (route) => route.fulfill({ status: 403, contentType: "application/json", body }));
    await open(page, fight(110));
    await expect(page.getByTestId("not-shown").getByRole("listitem")).toHaveCount(1);
    await expect(page.getByTestId("not-shown")).toContainText("This is not for you.");
    await clickAt(page, [1000, 1250]);
    await expect(page.getByTestId("picked")).toContainText("Björn");
    await expect(page.getByTestId("picked")).not.toContainText("Unconscious");
  });
});

test.describe("addresses that lead nowhere", () => {
  test.use({ caused: [/404/] });

  test("an unknown run", async ({ page }) => {
    await page.goto("/run/nothing");
    await expect(page.getByRole("alert")).toHaveText("There is no such finished run.");
    await page.getByRole("link", { name: "All runs" }).click();
    await expect(page.getByRole("link", { name: "made_up_fight" })).toBeVisible();
  });

  test("an unknown page", async ({ page }) => {
    await page.goto("/nothing");
    await expect(page.getByRole("alert")).toHaveText("There is no such page.");
  });
});

test.describe("a program that does not load", () => {
  test.use({ caused: [/./] });

  test("says so", async ({ page }) => {
    await page.route("**/*.wasm", (route) => route.abort());
    await page.goto("/");
    await expect(page.getByRole("status")).toHaveText("The viewer could not be loaded. Reload the page.");
    await expect(page.getByRole("progressbar")).toHaveCount(0);
  });
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 360, height: 740 }, hasTouch: true });

  test("everything is in reach", async ({ page }) => {
    const button = page.getByTestId("open-panel");
    for (const address of ["/", fight(100), "/run/fight/tables"]) {
      await page.goto(address);
      await expect(page.getByRole("main")).toBeVisible();
      if (address.includes("t=")) await button.click();
      const wide = await page.evaluate(() => document.documentElement.scrollWidth);
      expect(wide, address).toBeLessThanOrEqual(360);
      const small = await page.evaluate(() => {
        const all = [...document.querySelectorAll("a, button, select, input, label")].filter((one) => one.checkVisibility());
        const tall = (one: Element) => Math.max(one.getBoundingClientRect().height, one.closest("label")?.getBoundingClientRect().height ?? 0);
        return all.filter((one) => tall(one) < 24).map((one) => one.outerHTML);
      });
      expect(small, address).toEqual([]);
    }
  });

  test("a finger picks and opens no card", async ({ page }) => {
    await open(page, fight(80));
    const [x, y] = await onScreen(page, [1120, 1300], NEAR, MAP);
    await page.locator(MAP).tap({ position: { x, y } });
    await expect(page).toHaveURL(/pick=man\.1(&|$)/);
    await page.waitForTimeout(600);
    await expect(page.getByTestId("card")).toHaveCount(0);
  });

  test("the panel opens and closes", async ({ page }) => {
    await open(page, fight(100));
    const button = page.getByTestId("open-panel");
    const side = page.getByRole("complementary", { name: "Run" });
    await expect(side).toBeHidden();
    await expect(button).toHaveAttribute("aria-expanded", "false");
    await button.click();
    await expect(side).toBeVisible();
    await expect(button).toHaveAttribute("aria-expanded", "true");
    await side.getByLabel("Shots").focus();
    await page.keyboard.press("Escape");
    await expect(side).toBeHidden();
    await expect(button).toBeFocused();
  });
});

test("the tables keep the moment", async ({ page }) => {
  await open(page, fight(100, "&core.side=west"));
  await page.keyboard.press("ArrowRight");
  await expect(clock(page)).toHaveText(/^0:01:45/);
  await page.waitForTimeout(1000);
  await page.getByRole("link", { name: "Tables" }).click();
  await page.getByRole("button", { name: /^core\.shot / }).click();
  await expect(page.getByLabel("Minute", { exact: true })).toHaveValue("1");
  await page.getByRole("link", { name: "Back to the map" }).click();
  await expect(clock(page)).toHaveText(/^0:01:45/);
  await expect(page.getByLabel("Side")).toHaveValue("west");
});
