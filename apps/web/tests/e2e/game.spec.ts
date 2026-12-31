import { expect, test } from "@playwright/test";

test("home page loads and plays a successful turn", async ({ page }) => {
  await page.goto("/Nhodo-Game/");
  await expect(page.getByRole("heading", { name: "Play Nhodo" })).toBeVisible();
  await expect(page.getByLabel("Nhodo arena")).toBeVisible();

  await page.getByRole("button", { name: "Toss striker" }).click();
  await page.getByRole("button", { name: "Begin sweep" }).click();
  await page.getByRole("button", { name: "Sweep pebble" }).click();
  await page.getByRole("button", { name: "Advance tick" }).click();
  await page.getByRole("button", { name: "Advance tick" }).click();
  await expect(
    page.getByRole("button", { name: "Catch", exact: true }),
  ).toBeEnabled();
  await page.getByRole("button", { name: "Catch", exact: true }).click();

  await expect(page.locator(".status")).toContainText(
    "Success! Pebbles banked and stage advanced.",
  );
  await expect(page.getByText("Active: Player 2")).toBeVisible();
  await expect(page.getByText("1 banked")).toBeVisible();
});

test("insufficient sweep is a foul and passes the turn", async ({ page }) => {
  await page.goto("/Nhodo-Game/");
  await page.getByRole("button", { name: "Toss striker" }).click();
  await page.getByRole("button", { name: "Begin sweep" }).click();
  await page.getByRole("button", { name: "Advance tick" }).click();
  await page.getByRole("button", { name: "Advance tick" }).click();
  await page.getByRole("button", { name: "Catch", exact: true }).click();

  await expect(page.locator(".status")).toContainText(
    "Foul: insufficient sweep",
  );
  await expect(page.getByText("Active: Player 2")).toBeVisible();
});
