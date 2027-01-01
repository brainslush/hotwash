// `mise run shots`: pictures of the sheet and the page per look and width, to look at. The checks find what is
// missing, not what is ugly.
import { rmSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "@playwright/test";
import { VIEWER } from "./playwright.config";
import { open } from "./sheet";
import { fight, open as openViewer, restAt } from "./viewer";

const OUT = resolve(__dirname, "../target/shots");

test("shots", async ({ page }) => {
  test.setTimeout(5 * 60_000);
  rmSync(OUT, { recursive: true, force: true });
  for (const look of ["dark", "game"]) {
    for (const [width, height] of [[1400, 900], [390, 800]]) {
      await page.setViewportSize({ width, height });
      for (const [name, query] of [["sheet", ""], ["map", "&things=no&at=1200,1200,2300"], ["near", "&things=no&at=1040,1060,380"]]) {
        await open(page, `look=${look}&map=round${query}`);
        await page.waitForTimeout(500);
        await page.screenshot({ path: join(OUT, `${look}-${width}-${name}.png`) });
      }
      if (width < 1000) continue;
      for (const [name, view] of [["near", "1180,1250,520"], ["far", "1200,1200,2400"]]) {
        for (const seconds of [80, 90, 110, 160]) {
          await open(page, `look=${look}&run=fight&t=${seconds}&at=${view}&o.core.markers=on`);
          await page.screenshot({ path: join(OUT, `${look}-fight-${seconds}-${name}.png`) });
        }
      }
    }
  }
});

test("shots of the page", async ({ page }) => {
  test.setTimeout(5 * 60_000);
  for (const [width, height] of [[1400, 900], [360, 740]]) {
    await page.setViewportSize({ width, height });
    await page.goto(VIEWER);
    await page.getByRole("link", { name: "made_up_fight" }).waitFor();
    await page.screenshot({ path: join(OUT, `page-${width}-list.png`) });
    for (const look of ["dark", "game"]) {
      await openViewer(page, `${VIEWER}${fight(100, `&look=${look}&pick=man.2`)}`);
      await page.screenshot({ path: join(OUT, `page-${width}-run-${look}.png`) });
      // One bleeds, the other's heart has stopped.
      await openViewer(page, `${VIEWER}/run/fight?t=0:01:45&at=1000,1250&wide=300&look=${look}`);
      await page.screenshot({ path: join(OUT, `page-${width}-bleeds-${look}.png`) });
      await openViewer(page, `${VIEWER}${fight(116, `&look=${look}`)}`);
      await page.screenshot({ path: join(OUT, `page-${width}-arrest-${look}.png`) });
    }
    for (const look of ["dark", "game"]) {
      for (const seconds of [92, 149, 151]) {
        await openViewer(page, `${VIEWER}${fight(seconds, `&look=${look}`)}`);
        await page.screenshot({ path: join(OUT, `page-${width}-close-${seconds}-${look}.png`) });
      }
      const far = `/run/fight?t=0:01:32&at=1200,1200&wide=2300&look=${look}&pick=man.1`;
      await openViewer(page, `${VIEWER}${far}`);
      await page.screenshot({ path: join(OUT, `page-${width}-far-${look}.png`) });
      for (const wide of [2500, 1600, 700]) {
        await openViewer(page, `${VIEWER}/run/fight?t=0:03:00&at=1000,1100&wide=${wide}&look=${look}&pick=cluster.11`);
        await page.screenshot({ path: join(OUT, `page-${width}-flank-${wide}-${look}.png`) });
      }
    }
    for (const [name, view] of [
      ["between", "t=0:10:00&at=7500,7500&wide=3000"],
      ["column", "t=0:10:00&at=14450,7500&wide=3200"],
      ["leaving", "t=0:03:50&at=7500,13500&wide=3500"],
      ["mixed", "t=0:11:40&at=7500,13500&wide=3500&pick=cluster.130"],
      ["mixed-later", "t=0:19:30&at=7500,13500&wide=3500"],
      ["names", "t=0:33:50&at=7500,13500&wide=3500"],
    ]) {
      await openViewer(page, `${VIEWER}/run/meet?${view}`);
      await page.screenshot({ path: join(OUT, `page-${width}-meet-${name}.png`) });
    }
    if (width >= 760) {
      await openViewer(page, `${VIEWER}${fight(110)}`);
      await restAt(page, [1350, 1200]);
      await page.getByTestId("card").waitFor();
      await page.screenshot({ path: join(OUT, `page-${width}-card.png`) });
    }
    await openViewer(page, `${VIEWER}${fight(126, "&pick=man.2")}`);
    if (width < 760) {
      await page.getByTestId("open-panel").click();
      await page.screenshot({ path: join(OUT, `page-${width}-panel.png`) });
    }
    await page.getByText("bandage broken off").scrollIntoViewIfNeeded();
    await page.screenshot({ path: join(OUT, `page-${width}-medical.png`) });
    await page.goto(`${VIEWER}/run/fight/tables?t=0:01:40`);
    await page.getByRole("button", { name: /^core\.s / }).click();
    await page.getByRole("table").waitFor();
    await page.screenshot({ path: join(OUT, `page-${width}-tables.png`) });
  }
});
