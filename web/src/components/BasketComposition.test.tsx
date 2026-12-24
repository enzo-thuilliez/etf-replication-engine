import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { BasketComposition } from "./BasketComposition";
import { basket, index, securities } from "./fixtures";

function tickers(): string[] {
  const body = screen.getAllByRole("rowgroup")[1];
  return within(body)
    .getAllByRole("rowheader")
    .map((cell) => cell.textContent ?? "");
}

describe("BasketComposition", () => {
  it("shows one row per ticker with basket, index and active weights", () => {
    render(<BasketComposition basket={basket} index={index} securities={securities} />);

    expect(screen.getByRole("heading", { name: "Basket vs Test Index" })).toBeInTheDocument();
    const aapl = screen.getByRole("row", { name: /AAPL/ });
    expect(
      within(aapl)
        .getAllByRole("cell")
        .map((c) => c.textContent),
    ).toEqual(["Information Technology", "65.00%", "50.00%", "+15.00 pp"]);
    const xom = screen.getByRole("row", { name: /XOM/ });
    expect(
      within(xom)
        .getAllByRole("cell")
        .map((c) => c.textContent),
    ).toEqual(["Energy", "0.00%", "20.00%", "−20.00 pp"]);
  });

  it("starts sorted by index weight, largest first", () => {
    render(<BasketComposition basket={basket} index={index} securities={securities} />);
    expect(tickers()).toEqual(["AAPL", "MSFT", "XOM", "ZZZZ"]);
    expect(screen.getByRole("columnheader", { name: "Index" })).toHaveAttribute(
      "aria-sort",
      "descending",
    );
  });

  it("sorts by a column on click and reverses on a second click", async () => {
    const user = userEvent.setup();
    render(<BasketComposition basket={basket} index={index} securities={securities} />);

    await user.click(screen.getByRole("button", { name: "Active" }));
    expect(tickers()).toEqual(["AAPL", "ZZZZ", "MSFT", "XOM"]);

    await user.click(screen.getByRole("button", { name: "Active" }));
    expect(tickers()).toEqual(["XOM", "MSFT", "ZZZZ", "AAPL"]);
    expect(screen.getByRole("columnheader", { name: "Active" })).toHaveAttribute(
      "aria-sort",
      "ascending",
    );

    await user.click(screen.getByRole("button", { name: "Ticker" }));
    expect(tickers()).toEqual(["AAPL", "MSFT", "XOM", "ZZZZ"]);
  });

  it("draws the basket and index bars", () => {
    const { container } = render(
      <BasketComposition basket={basket} index={index} securities={securities} />,
    );
    expect(container.querySelector(".recharts-wrapper")).not.toBeNull();
    expect(screen.getByText("Basket", { selector: ".recharts-legend-item-text" })).toBeVisible();
    expect(screen.getByText("Index", { selector: ".recharts-legend-item-text" })).toBeVisible();
  });
});
