import { useId, useState } from "react";

/** One turn of the conversation with the agent (Phase 3 fills these in). */
export interface ChatMessage {
  id: string;
  role: "user" | "agent";
  text: string;
}

export interface ChatPanelProps {
  /** Empty until the agent exists. */
  messages?: readonly ChatMessage[];
}

/**
 * The agent chat's place in the layout: a collapsible side panel with a message list and an
 * input. Phase 2 ships it disabled, with no LLM or network call; Phase 3 (src/agent/) wires it.
 */
export function ChatPanel({ messages = [] }: ChatPanelProps) {
  const [open, setOpen] = useState(true);
  const bodyId = useId();
  const inputId = useId();

  return (
    <aside aria-labelledby={`${bodyId}-title`}>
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
        <p>Coming in Phase 3: ask the agent to optimize, explain or cost a rebalance.</p>
        <ol aria-label="Messages">
          {messages.map((message) => (
            <li key={message.id} data-role={message.role}>
              <strong>{message.role === "user" ? "You" : "Agent"}:</strong> {message.text}
            </li>
          ))}
        </ol>
        <form onSubmit={(event) => event.preventDefault()}>
          <label htmlFor={inputId}>Message</label>
          <input id={inputId} disabled placeholder="The agent is not available yet" />
          <button type="submit" disabled>
            Send
          </button>
        </form>
      </div>
    </aside>
  );
}
