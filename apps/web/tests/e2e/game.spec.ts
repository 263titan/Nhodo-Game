import { expect, test } from "@playwright/test";

test("mobile player can complete the two-toss Nhodo loop", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/Nhodo-Game/");

  await expect(page.getByRole("heading", { name: /Find your rhythm/i })).toBeVisible();
  await expect(page.getByTestId("nhodo-scene")).toBeVisible();
  await expect(page.locator(".nhodo-scene canvas")).toBeVisible();

  await page.getByText("Learn the two-toss rhythm").click();
  await expect(page.getByRole("heading", { name: "Scoop out" })).toBeVisible();
  await expect(page.getByText(/SCENE DEMONSTRATION/)).toBeVisible();
  await page.getByRole("button", { name: "CLOSE ×" }).click();

  await page.getByRole("button", { name: "↑ TOSS THE AMAI" }).click();
  await page.getByRole("button", { name: "Scoop vana 1" }).click();
  await page.getByRole("button", { name: "CATCH THE AMAI" }).click();

  await expect(page.getByRole("heading", { name: "Ready when you are." })).toBeVisible();
  await page.getByRole("button", { name: "↑ TOSS THE AMAI" }).click();
  await page.getByRole("button", { name: "Select vana 1 to bank" }).click();
  await page.getByRole("button", { name: /RETURN THE REST · BANK 1/ }).click();
  await page.getByRole("button", { name: "CATCH THE AMAI" }).click();

  await expect(page.locator(".bank-zone .zone-heading strong")).toHaveText("1");
  await expect(page.locator(".held-zone .zone-heading strong")).toHaveText("0");
  await expect(page.getByText("Catch complete.")).toBeVisible();
});

test("a missed amai returns temporary vana without losing banked stones", async ({ page }) => {
  await page.goto("/Nhodo-Game/");
  await page.getByRole("button", { name: "↑ TOSS THE AMAI" }).click();
  await page.getByRole("button", { name: "Scoop vana 1" }).click();

  await expect(page.getByRole("button", { name: "CATCH THE AMAI" })).toBeVisible();
  await page.waitForTimeout(1250);

  await expect(page.getByText(/The amai slipped/)).toBeVisible();
  await expect(page.locator(".held-zone .zone-heading strong")).toHaveText("0");
  await expect(page.locator(".bank-zone .zone-heading strong")).toHaveText("0");
});

test("mobile player can clear the complete first stage", async ({ page }) => {
  test.setTimeout(180_000);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/Nhodo-Game/");

  for (let sweep = 0; sweep < 12; sweep += 1) {
    await page.getByRole("button", { name: "↑ TOSS THE AMAI" }).click();

    const pitStones = page.getByRole("button", { name: /^Scoop vana \d+$/ });
    await expect(pitStones.first()).toBeEnabled();
    while (await pitStones.count()) {
      await pitStones.first().click();
    }

    await page.getByRole("button", { name: "CATCH THE AMAI" }).click();
    await expect(page.getByRole("heading", { name: "Ready when you are." })).toBeVisible();

    await page.getByRole("button", { name: "↑ TOSS THE AMAI" }).click();
    await page.getByRole("button", { name: /^Select vana \d+ to bank$/ }).first().click();
    await page.getByRole("button", { name: /RETURN THE REST · BANK 1/ }).click();
    await page.getByRole("button", { name: "CATCH THE AMAI" }).click();
  }

  await expect(page.locator(".stage-mark strong")).toHaveText("02");
  await expect(page.locator(".bank-zone .zone-heading strong")).toHaveText("12");
  await expect(page.getByText("Catch complete.")).toBeVisible();
});
