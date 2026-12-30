import { describe, expect, it, vi } from "vitest";
import { createAgentClient, describeAgentError } from "./agent";

function respond(status: number, body?: unknown) {
  return vi.fn(async () =>
    body === undefined
      ? new Response("not json", { status })
      : new Response(JSON.stringify(body), { status }),
  );
}

const conversation = [{ role: "user" as const, content: "hi" }];

describe("agent client", () => {
  it("posts the conversation to /agent/chat", async () => {
    const fetchFn = respond(200, { reply: "hello", tool_calls: [] });
    const result = await createAgentClient(fetchFn).chat(conversation);

    expect(result).toEqual({ ok: true, value: { reply: "hello", tool_calls: [] } });
    expect(fetchFn).toHaveBeenCalledWith("/agent/chat", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ messages: conversation }),
    });
  });

  it("returns the service's agent_error reason", async () => {
    const result = await createAgentClient(
      respond(502, { kind: "agent_error", reason: "RuntimeError: boom" }),
    ).chat(conversation);

    expect(result).toEqual({ ok: false, error: { type: "agent", reason: "RuntimeError: boom" } });
  });

  it("treats a gateway error without a body as the service being down", async () => {
    const result = await createAgentClient(respond(502)).chat(conversation);

    expect(result.ok).toBe(false);
    if (!result.ok) expect(describeAgentError(result.error)).toMatch(/make run-agent-api/);
  });

  it("treats a network failure as the service being down", async () => {
    const fetchFn = vi.fn(async () => {
      throw new TypeError("Failed to fetch");
    });
    const result = await createAgentClient(fetchFn).chat(conversation);

    expect(result).toEqual({
      ok: false,
      error: { type: "unavailable", message: "cannot reach the agent: TypeError: Failed to fetch" },
    });
  });

  it("reports any other answer as unexpected", async () => {
    const result = await createAgentClient(respond(422, { detail: [] })).chat(conversation);

    expect(result).toEqual({
      ok: false,
      error: { type: "unexpected", status: 422, message: "unexpected response with status 422" },
    });
  });
});
