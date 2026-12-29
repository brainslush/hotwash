// `mise run shots`: pictures of the sheet per look and width, to look at. The checks find what is
// missing, not what is ugly.
import { rmSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "@playwright/test";
import { open } from "./sheet";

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
