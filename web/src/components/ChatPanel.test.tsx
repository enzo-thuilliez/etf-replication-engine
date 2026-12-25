import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ChatPanel } from "./ChatPanel";

describe("ChatPanel", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("is disabled and says the agent comes in Phase 3", () => {
    render(<ChatPanel />);

    expect(screen.getByText(/Coming in Phase 3/)).toBeVisible();
    expect(screen.getByLabelText("Message")).toBeDisabled();
    expect(screen.getByRole("button", { name: "Send" })).toBeDisabled();
    expect(
      within(screen.getByRole("list", { name: "Messages" })).queryAllByRole("listitem"),
    ).toEqual([]);
  });

  it("collapses and expands", async () => {
    const user = userEvent.setup();
    render(<ChatPanel />);
    const toggle = screen.getByRole("button", { name: "Agent chat" });

    expect(toggle).toHaveAttribute("aria-expanded", "true");
    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByText(/Coming in Phase 3/)).not.toBeVisible();
    await user.click(toggle);
    expect(screen.getByText(/Coming in Phase 3/)).toBeVisible();
  });

  it("lists the messages it is given, without any network call", () => {
    const fetchSpy = vi.fn();
    vi.stubGlobal("fetch", fetchSpy);
    render(
      <ChatPanel
        messages={[
          { id: "1", role: "user", text: "Optimize with 10 positions" },
          { id: "2", role: "agent", text: "Here is the proposal." },
        ]}
      />,
    );

    const items = within(screen.getByRole("list", { name: "Messages" })).getAllByRole("listitem");
    expect(items.map((item) => item.textContent)).toEqual([
      "You: Optimize with 10 positions",
      "Agent: Here is the proposal.",
    ]);
    expect(fetchSpy).not.toHaveBeenCalled();
  });
});
