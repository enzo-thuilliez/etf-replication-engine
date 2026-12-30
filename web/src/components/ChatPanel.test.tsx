import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { AgentClient, AgentMessage, AgentResult } from "../api/agent";
import { ChatPanel } from "./ChatPanel";

function fakeClient(...results: AgentResult[]) {
  const calls: AgentMessage[][] = [];
  const client: AgentClient = {
    chat: vi.fn(async (messages: readonly AgentMessage[]) => {
      calls.push([...messages]);
      const next = results.shift();
      if (!next) throw new Error("no scripted result left");
      return next;
    }),
  };
  return { client, calls };
}

function items() {
  return within(screen.getByRole("list", { name: "Messages" }))
    .queryAllByRole("listitem")
    .filter((item) => item.parentElement?.getAttribute("aria-label") === "Messages");
}

describe("ChatPanel", () => {
  it("starts empty with a hint, and Send waits for a message", () => {
    render(<ChatPanel client={fakeClient().client} />);

    expect(screen.getByText(/Ask the agent/)).toBeVisible();
    expect(screen.getByLabelText("Message")).toBeEnabled();
    expect(screen.getByRole("button", { name: "Send" })).toBeDisabled();
    expect(items()).toEqual([]);
  });

  it("collapses and expands", async () => {
    const user = userEvent.setup();
    render(<ChatPanel client={fakeClient().client} />);
    const toggle = screen.getByRole("button", { name: "Agent chat" });

    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByText(/Ask the agent/)).not.toBeVisible();
    await user.click(toggle);
    expect(screen.getByText(/Ask the agent/)).toBeVisible();
  });

  it("sends the conversation and shows the reply with its tool calls", async () => {
    const user = userEvent.setup();
    const { client, calls } = fakeClient(
      {
        ok: true,
        value: {
          reply: "Tracking error: 305.3 bps.",
          tool_calls: [{ name: "optimize_basket", args: {}, ok: true, error: null }],
        },
      },
      { ok: true, value: { reply: "Which current basket?", tool_calls: [] } },
    );
    render(<ChatPanel client={client} />);

    await user.type(screen.getByLabelText("Message"), "Optimize with 12 names");
    await user.click(screen.getByRole("button", { name: "Send" }));

    expect(await screen.findByText(/Tracking error: 305.3 bps/)).toBeVisible();
    expect(
      within(screen.getByRole("list", { name: "Tool calls" })).getByText("optimize_basket"),
    ).toBeVisible();
    expect(screen.getByLabelText("Message")).toHaveValue("");

    await user.type(screen.getByLabelText("Message"), "What would it cost?");
    await user.click(screen.getByRole("button", { name: "Send" }));
    await screen.findByText(/Which current basket/);

    expect(calls).toEqual([
      [{ role: "user", content: "Optimize with 12 names" }],
      [
        { role: "user", content: "Optimize with 12 names" },
        { role: "assistant", content: "Tracking error: 305.3 bps." },
        { role: "user", content: "What would it cost?" },
      ],
    ]);
    expect(items().map((item) => item.dataset.role)).toEqual(["user", "agent", "user", "agent"]);
  });

  it("shows a failed tool call with the engine's reason", async () => {
    const user = userEvent.setup();
    const { client } = fakeClient({
      ok: true,
      value: {
        reply: "NOPE is not in the universe.",
        tool_calls: [
          {
            name: "compute_tracking_error",
            args: {},
            ok: false,
            error: '{"kind":"unknown_ticker","ticker":"NOPE"}',
          },
        ],
      },
    });
    render(<ChatPanel client={client} />);

    await user.type(screen.getByLabelText("Message"), "TE of NOPE");
    await user.click(screen.getByRole("button", { name: "Send" }));

    expect(await screen.findByText(/failed: .*unknown_ticker/)).toBeVisible();
  });

  it("says when the agent is not running, and keeps the question", async () => {
    const user = userEvent.setup();
    const { client } = fakeClient({
      ok: false,
      error: { type: "unavailable", message: "the agent answered 502: is it running?" },
    });
    render(<ChatPanel client={client} />);

    await user.type(screen.getByLabelText("Message"), "hello");
    await user.click(screen.getByRole("button", { name: "Send" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Agent unavailable: the agent answered 502",
    );
    expect(items().map((item) => item.textContent)).toEqual(["You: hello"]);
  });

  it("shows the agent's own error reason", async () => {
    const user = userEvent.setup();
    const { client } = fakeClient({
      ok: false,
      error: { type: "agent", reason: "RuntimeError: deployment not found" },
    });
    render(<ChatPanel client={client} />);

    await user.type(screen.getByLabelText("Message"), "hello");
    await user.click(screen.getByRole("button", { name: "Send" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Agent error: RuntimeError: deployment not found",
    );
  });
});
