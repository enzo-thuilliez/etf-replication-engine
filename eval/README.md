# Agent evaluation

The agent is evaluated against the contract in [AGENTS.md](../AGENTS.md): did it call the right
tool, with the right arguments, and does its answer reflect the tool's output?

## Golden scenarios

[`scenarios.json`](scenarios.json) holds the reference cases, loaded by
`agent.evals.scenarios`. Each case has:

- `turns`: what the user says, one string per turn;
- `expected.tool_calls`: the calls a correct agent makes, in order. `args` lists only what the
  prompt specifies, so the engine's defaults fill the rest. `"$result[0].basket"` stands for the
  `basket` field of the first call's result, which is how chained calls are written;
- `outcome` per call: `ok`, `infeasible` or `error:<kind>`;
- `expected.answer_must_include`: text the answer must contain, such as the engine's reason;
- `expected.clarify`: the agent must ask a question and call no tool.

`tests/test_golden_scenarios.py` replays every expected call against the real `mcp-server` and
checks the outcomes, so the scenarios cannot drift from the engine.

## Still to come

- **Deterministic scoring of an agent run** against these scenarios: tool correctness, argument
  match, numbers grounded in tool results.
- **LLM-judged metrics** (`deepeval`/`ragas`) and a baseline report on Azure OpenAI.
