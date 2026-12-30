// Client for the agent chat service (`make run-agent-api`, src/agent/server.py, ADR 0003).
//
// The service is stateless: every call sends the whole conversation. Like the API client, it
// returns a result instead of throwing, so the panel can show the reason of a failure.

import type { Fetch } from "./client";

/** Base path of the chat service as the browser sees it (the dev proxy and nginx strip it). */
export const AGENT_BASE = "/agent";

export interface AgentMessage {
  role: "user" | "assistant";
  content: string;
}

/** One tool call of the agent's turn, as the chat service reports it. */
export interface AgentToolCall {
  name: string;
  args: Record<string, unknown>;
  ok: boolean;
  /** The engine's error, when the call failed. */
  error: string | null;
}

export interface AgentReply {
  reply: string;
  tool_calls: AgentToolCall[];
}

export type AgentError =
  /** The service is not running, or the proxy got no answer from it. */
  | { type: "unavailable"; message: string }
  /** The model or its MCP session failed; `reason` is the service's own. */
  | { type: "agent"; reason: string }
  /** Anything else: a status or a body this client does not expect. */
  | { type: "unexpected"; status: number; message: string };

export type AgentResult = { ok: true; value: AgentReply } | { ok: false; error: AgentError };

export interface AgentClient {
  chat(messages: readonly AgentMessage[]): Promise<AgentResult>;
}

export function createAgentClient(
  fetchFn: Fetch = (input, init) => fetch(input, init),
  base: string = AGENT_BASE,
): AgentClient {
  return {
    async chat(messages) {
      let response: Response;
      try {
        response = await fetchFn(`${base}/chat`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ messages }),
        });
      } catch (cause) {
        return unavailable(`cannot reach the agent: ${String(cause)}`);
      }
      let body: unknown;
      try {
        body = await response.json();
      } catch {
        body = undefined;
      }
      if (response.ok && isReply(body)) {
        return { ok: true, value: body };
      }
      if (isAgentError(body)) {
        return { ok: false, error: { type: "agent", reason: body.reason } };
      }
      if (response.status >= 502 && response.status <= 504) {
        return unavailable(
          `the agent answered ${response.status}: is it running (make run-agent-api)?`,
        );
      }
      return {
        ok: false,
        error: {
          type: "unexpected",
          status: response.status,
          message: `unexpected response with status ${response.status}`,
        },
      };
    },
  };
}

function unavailable(message: string): AgentResult {
  return { ok: false, error: { type: "unavailable", message } };
}

function isReply(body: unknown): body is AgentReply {
  return (
    typeof body === "object" &&
    body !== null &&
    typeof (body as AgentReply).reply === "string" &&
    Array.isArray((body as AgentReply).tool_calls)
  );
}

function isAgentError(body: unknown): body is { kind: "agent_error"; reason: string } {
  return (
    typeof body === "object" &&
    body !== null &&
    (body as { kind?: unknown }).kind === "agent_error" &&
    typeof (body as { reason?: unknown }).reason === "string"
  );
}

/** One line for the user, with the service's own reason when it gave one. */
export function describeAgentError(error: AgentError): string {
  switch (error.type) {
    case "unavailable":
      return `Agent unavailable: ${error.message}`;
    case "agent":
      return `Agent error: ${error.reason}`;
    case "unexpected":
      return `Unexpected agent response: ${error.message}`;
  }
}

export const agent = createAgentClient();
