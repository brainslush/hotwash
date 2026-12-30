import { test as base, expect, type Page } from "@playwright/test";
import { VIEWER } from "./playwright.config";
import { colours, onScreen } from "./sheet";

export const MAP = ".map-place";
/** East of the middle, where the made-up fight is (tools/synth/src/fight.rs). */
export const NEAR: [number, number, number] = [1150, 1250, 700];

/** Fails on every error in the console that the test did not cause and name in `caused`. */
export const test = base.extend<{ caused: RegExp[] }>({
  baseURL: VIEWER,
  caused: async ({}, use) => use([]),
  context: async ({ context, caused }, use) => {
    const errors: string[] = [];
    context.on("console", (message) => message.type() === "error" && errors.push(message.text()));
    context.on("weberror", (error) => errors.push(error.error().message));
    await use(context);
    expect(errors.filter((error) => !caused.some((known) => known.test(error)))).toEqual([]);
  },
});

/** The address of a moment of the made-up fight. */
export const fight = (seconds: number, more = "") =>
  `/run/fight?t=0:0${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}&at=${NEAR[0]},${NEAR[1]}&wide=${NEAR[2]}${more}`;

export const clock = (page: Page) => page.getByTestId("clock");
export const timeline = (page: Page) => page.getByRole("slider", { name: "Time" });

/** Opens a moment of the fight and waits until men and map are there. */
export async function open(page: Page, address: string) {
  await page.goto(address);
  await settled(page);
}

export async function settled(page: Page) {
  await expect(page.locator(`${MAP} canvas`)).toBeVisible();
  // The state of the map is empty too before the first piece is asked for.
  await page.waitForLoadState("networkidle");
  await expect(page.getByTestId("wait")).toHaveText("");
  await expect(page.getByTestId("map-state")).toHaveText("");
  await page.waitForTimeout(400);
}

export async function clickAt(page: Page, place: [number, number], view = NEAR) {
  const [x, y] = await onScreen(page, place, view, MAP);
  await page.locator(MAP).click({ position: { x, y } });
}

/** Rests the mouse on a place. */
export async function restAt(page: Page, place: [number, number], view = NEAR) {
  const [x, y] = await onScreen(page, place, view, MAP);
  const box = (await page.locator(MAP).boundingBox())!;
  await page.mouse.move(box.x + x - 30, box.y + y);
  await page.mouse.move(box.x + x, box.y + y, { steps: 3 });
}

export const seen = (page: Page, places: [number, number][] = []) => colours(page, places, MAP);

/** The minutes asked for of the men's places, in order. */
export function minutesAsked(page: Page): number[] {
  const asked: number[] = [];
  page.on("request", (request) => {
    const minute = /\/tables\/core\.s\/(\d+)/.exec(request.url())?.[1];
    if (minute) asked.push(Number(minute));
  });
  return asked;
}
