import { expect, test, type Page } from "@playwright/test";

// Every figure checked here comes from the real engine; the test only checks that the
// dashboard shows it, not its value.

async function fill(page: Page, label: string | RegExp, value: string) {
  const field = page.getByLabel(label);
  await field.fill(value);
}

test("optimizes from a current basket, then shows the engine's reason for an infeasible input", async ({
  page,
}) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Optimize the basket" })).toBeVisible();

  await fill(page, "Max weight (%)", "10");
  await fill(page, "Max positions", "12");
  await fill(page, "Transaction cost (bps)", "10");
  await fill(page, /^Current basket/, "AAPL 50\nMSFT 30\nXOM 20");
  await page.getByRole("button", { name: "Optimize" }).click();

  await expect(page.getByText(/expected tracking error [\d.]+ bps/)).toBeVisible();
  await expect(page.getByRole("heading", { name: /^Basket vs / })).toBeVisible();
  await expect(page.getByRole("table", { name: /Active weight by sector/ })).toBeVisible();
  const tracking = page.getByRole("region", { name: "Tracking error" });
  await expect(tracking.getByText(/[\d.]+ bps/).first()).toBeVisible();

  // The lookback bound comes from the API (`history_days` on GET /indices/{id}).
  const lookback = tracking.getByLabel("Lookback (trading days)");
  await expect(lookback).toHaveAttribute("max", /^\d+$/);
  const historyDays = await lookback.getAttribute("max");
  await expect(lookback).toHaveAttribute("placeholder", `Full history (${historyDays} days)`);
  await lookback.fill("60");
  await tracking.getByRole("button", { name: "Apply" }).click();
  await expect(tracking.getByText(/[\d.]+ bps/).first()).toBeVisible();
  const rebalance = page.getByRole("region", { name: "Rebalance from the current basket" });
  await expect(rebalance.getByText("Turnover")).toBeVisible();

  await fill(page, "Max weight (%)", "1");
  await page.getByRole("button", { name: "Optimize" }).click();
  await expect(page.getByRole("alert")).toContainText("Infeasible:");
  await expect(page.getByRole("alert")).toContainText("max_weight");
});
