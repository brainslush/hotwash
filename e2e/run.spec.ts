import { expect, type Page, test } from "@playwright/test";
import { colours, onScreen, open } from "./sheet";

/** East of the middle, where the made-up fight is (tools/synth/src/fight.rs). */
const NEAR: [number, number, number] = [1150, 1250, 700];
const at = (view: [number, number, number]) => `at=${view.join()}`;
const fight = (page: Page, seconds: number, more = at(NEAR)) => open(page, `run=fight&t=${seconds}&${more}`);

async function click(page: Page, place: [number, number], view = NEAR) {
  const [x, y] = await onScreen(page, place, view);
  await page.locator("#map").click({ position: { x, y } });
}

test("a man can be picked and says who he is", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await fight(page, 80);
  await click(page, [1120, 1300]);
  await expect(page.locator("#picked")).toHaveText("Man(1)");
  for (const fact of ["Name: Anna", "Group: Alpha", "Health: 100 %"]) await expect(page.locator("#facts")).toContainText(fact);
  await expect(page.locator("#marks")).toHaveText("4 marks");
  await expect(page.locator("#off")).toHaveText("");
  await expect(page.locator("#problems")).toHaveText("");
  expect(errors).toEqual([]);
});

test("an unconscious man has another symbol", async ({ page }) => {
  // The symbol of a lying man is wider than that of a standing one and has a gap at its neck.
  const picture = async (seconds: number) => {
    await fight(page, seconds, `${at(NEAR)}&o.core.names=off`);
    const [x, y] = await onScreen(page, [1000, 1250], NEAR);
    const spots: [number, number][] = [];
    for (let i = -12; i <= 12; i += 2) spots.push([x + i, y]);
    return (await colours(page, spots)).at;
  };
  const awake = await picture(95);
  expect(await picture(90)).toEqual(awake);
  expect(await picture(110)).not.toEqual(awake);
  await click(page, [1000, 1250]);
  await expect(page.locator("#facts")).toContainText("Unconscious since: 01:40");
});

test("a click on a kill goes five seconds before it", async ({ page }) => {
  await fight(page, 100);
  const kills = page.locator("#panel .kills button");
  await expect(kills).toHaveText(["01:30 Anna › Egon"]);
  await kills.first().click();
  await expect(page.locator("#moment")).toHaveText("85 s");
  await expect(page.locator("#picked")).toHaveText("Man(5)");
  await expect(page.locator("#panel")).toContainText("Nobody has been killed yet.");
});

test("from far men who are together are one marker", async ({ page }) => {
  const far: [number, number, number] = [1200, 1200, 4000];
  await fight(page, 20, at(far));
  // The middle of men 1 and 2; man 3 is too far away.
  await click(page, [1015, 1275], far);
  await expect(page.locator("#picked")).toHaveText("Man(1), Man(2)");
  await expect(page.locator("#facts")).toContainText("Alpha: 2 of 3 men, West");
});

test("a side can be chosen in the address", async ({ page }) => {
  await fight(page, 80, `${at(NEAR)}&o.core.side=east`);
  await click(page, [1120, 1300]);
  await expect(page.locator("#picked")).toHaveText("nothing");
  await click(page, [1350, 1250]);
  await expect(page.locator("#picked")).toHaveText("Man(5)");
});

test("a table without rows is no problem", async ({ page }) => {
  await page.route("**/tables/core.marker*", async (route) => {
    const url = route.request().url().replace("core.marker", "core.objgone");
    await route.fulfill({ response: await route.fetch({ url }) });
  });
  await fight(page, 80, `${at(NEAR)}&o.core.markers=on`);
  await click(page, [1120, 1300]);
  await expect(page.locator("#picked")).toHaveText("Man(1)");
  await expect(page.locator("#off")).toHaveText("");
});

test("the inspector shows a table of a plugin that is not in the build", async ({ page }) => {
  await page.goto("/?tables=fight");
  const table = (name: string) => page.getByRole("button", { name });
  await table("demo.note 250 rows").click();
  await expect(page.getByText("No rows in this minute.")).toBeVisible();
  await page.getByRole("button", { name: "Next minute" }).click();
  await expect(page.getByText("Page 1 of 3, 250 rows")).toBeVisible();
  await expect(page.locator("th")).toHaveText(["t", "text", "src", "arrived"]);
  await expect(page.locator("tbody tr")).toHaveCount(100);
  await page.getByRole("button", { name: "Next page" }).click();
  await page.getByRole("button", { name: "Next page" }).click();
  await expect(page.locator("tbody tr").last()).toContainText("note 249");
  await expect(page.locator("tbody tr")).toHaveCount(50);

  await table("core.fallen made by the viewer").click();
  await expect(page.locator("tbody tr")).toHaveCount(1);
  await page.getByLabel("Minute", { exact: true }).fill("99");
  await page.getByLabel("Minute", { exact: true }).press("Enter");
  await expect(page.getByLabel("Minute", { exact: true })).toHaveValue("4");
  await expect(page.getByText("No rows in this minute.")).toBeVisible();

  // An error can be tried again.
  await page.route("**/tables/core.kill/*", (route) => route.abort(), { times: 1 });
  await table("core.kill").click();
  await expect(page.getByRole("alert")).toHaveText("The server does not answer.");
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByText("No rows in this minute.")).toBeVisible();
});
