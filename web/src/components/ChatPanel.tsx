import { useId, useState, type FormEvent } from "react";
import {
  agent as defaultClient,
  describeAgentError,
  type AgentClient,
  type AgentMessage,
  type AgentToolCall,
} from "../api/agent";

/** One turn of the conversation as the panel shows it. */
export interface ChatMessage {
  id: string;
  role: "user" | "agent";
  text: string;
  /** The engine tool calls the agent made for this answer. */
  toolCalls?: readonly AgentToolCall[];
}

export interface ChatPanelProps {
  /** The chat service client; tests pass a fake. */
  client?: AgentClient;
}

/**
 * The agent chat: a collapsible side panel. Each send posts the whole conversation to the chat
 * service (ADR 0003) and shows the reply with the engine tool calls behind it, so every figure
 * can be traced to a tool (AGENTS.md principle 1).
 */
export function ChatPanel({ client = defaultClient }: ChatPanelProps) {
  const [open, setOpen] = useState(true);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [draft, setDraft] = useState("");
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const bodyId = useId();
  const inputId = useId();

  async function send(event: FormEvent) {
    event.preventDefault();
    const text = draft.trim();
    if (!text || pending) return;
    const userMessage: ChatMessage = { id: `u${messages.length}`, role: "user", text };
    const conversation = [...messages, userMessage];
    setMessages(conversation);
    setDraft("");
    setError(null);
    setPending(true);
    const result = await client.chat(conversation.map(toAgentMessage));
    setPending(false);
    if (!result.ok) {
      setError(describeAgentError(result.error));
      return;
    }
    setMessages([
      ...conversation,
      {
        id: `a${conversation.length}`,
        role: "agent",
        text: result.value.reply || "(no answer)",
        toolCalls: result.value.tool_calls,
      },
    ]);
  }

  return (
    <aside aria-labelledby={`${bodyId}-title`} className="chat">
      <h2 id={`${bodyId}-title`}>
        <button
          type="button"
          aria-expanded={open}
          aria-controls={bodyId}
          onClick={() => setOpen((previous) => !previous)}
        >
          Agent chat
        </button>
      </h2>
      <div id={bodyId} hidden={!open}>
        {messages.length === 0 && (
          <p className="muted">
            Ask the agent to optimize, explain or cost a rebalance. Every figure comes from the
            engine.
          </p>
        )}
        <ol aria-label="Messages" aria-live="polite">
          {messages.map((message) => (
            <li key={message.id} data-role={message.role}>
              <strong>{message.role === "user" ? "You" : "Agent"}:</strong> {message.text}
              {message.toolCalls && message.toolCalls.length > 0 && (
                <ul aria-label="Tool calls" className="tool-calls">
                  {message.toolCalls.map((call, index) => (
                    <li key={index} data-ok={call.ok}>
                      <code>{call.name}</code> {call.ok ? "ok" : `failed: ${call.error ?? ""}`}
                    </li>
                  ))}
                </ul>
              )}
            </li>
          ))}
        </ol>
        {pending && <p role="status">The agent is working…</p>}
        {error && <p role="alert">{error}</p>}
        <form onSubmit={send}>
          <label htmlFor={inputId}>Message</label>
          <input
            id={inputId}
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            placeholder="e.g. optimize with at most 10 positions"
            disabled={pending}
          />
          <button type="submit" disabled={pending || draft.trim() === ""}>
            Send
          </button>
        </form>
      </div>
    </aside>
  );
}

function toAgentMessage(message: ChatMessage): AgentMessage {
  return { role: message.role === "user" ? "user" : "assistant", content: message.text };
}
