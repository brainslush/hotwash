import { expect, type Page } from "@playwright/test";

/** Opens the picture sheet and waits until its map is there. */
export async function open(page: Page, query: string) {
  await page.goto(`/?${query}`);
  await expect(page.locator("#progress")).toHaveText("complete");
  await expect(page.locator("#map canvas")).toBeVisible();
  await page.waitForTimeout(300);
}

export type Colour = [number, number, number];

/** The map as it is on the screen: how many colours it has, and those at some places in pixels. */
export async function colours(page: Page, places: [number, number][] = [], map = "#map"): Promise<{ at: Colour[]; count: number; text: string }> {
  // Without what is said about loading: it lies over the map and is not the picture.
  const text = (await page.locator(map).screenshot({ style: ".messages { visibility: hidden; }" })).toString("base64");
  const seen = await page.evaluate(async ({ text, places }) => {
    const image = await createImageBitmap(await (await fetch("data:image/png;base64," + text)).blob());
    const context = new OffscreenCanvas(image.width, image.height).getContext("2d")!;
    context.drawImage(image, 0, 0);
    const all = new Uint32Array(context.getImageData(0, 0, image.width, image.height).data.buffer);
    const at = places.map(([x, y]) => Array.from(context.getImageData(Math.round(x), Math.round(y), 1, 1).data.slice(0, 3)));
    return { at: at as [number, number, number][], count: new Set(all).size };
  }, { text, places });
  return { ...seen, text };
}

/** Where a place of the map is on the screen, seen from a camera. */
export async function onScreen(page: Page, place: [number, number], camera: [number, number, number], map = "#map"): Promise<[number, number]> {
  const box = (await page.locator(map).boundingBox())!;
  const metres = camera[2] / Math.min(box.width, box.height);
  return [box.width / 2 + (place[0] - camera[0]) / metres, box.height / 2 - (place[1] - camera[1]) / metres];
}
