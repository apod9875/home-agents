import { expect, type Page } from "@playwright/test";

/** Save a picture for the design review, if asked for. Nothing is loading or moving in it. */
export async function picture(page: Page, name: string): Promise<void> {
  if (!process.env.LOOK) return;
  await expect(page.getByRole("status", { name: "Loading" })).toHaveCount(0);
  await page.waitForTimeout(100);
  await page.evaluate(() => Promise.all(document.getAnimations().map(({ finished }) => finished)));
  await page.screenshot({ path: `../../../.impeccable/review/windows-${name}.png` });
}
