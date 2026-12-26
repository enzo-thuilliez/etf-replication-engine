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

## Scoring an agent run

`agent.evals.harness` plays a scenario's turns through the agent (any chat model), records the
tool calls, their results and the answers, then scores the run with checks that need no LLM
judge:

| Metric | Passes when |
| --- | --- |
| `tool_correctness` | the agent called exactly the expected tools, in order |
| `argument_match` | each expected call's arguments appear in the actual call (share of calls) |
| `grounded_numbers` | every number in the answers is in a tool result or in the user's words, rounded as written (share of numbers) |
| `error_surfaced` | every `answer_must_include` text is in the answers |
| `clarification` | an ambiguous request gets a question and no tool call |

A metric that does not apply is left out. A scenario passes when every applicable metric is 1.
`report_json` and `report_markdown` give the per-scenario table and the overall means.

`tests/test_eval_harness.py` checks that an agent following the scenarios exactly passes all of
them on the real engine, and that each kind of failure is caught: a wrong tool, wrong arguments,
an invented number, a hidden error, a missing question.

## Still to come

- **Running a real model on the scenarios,** with LLM-judged metrics (`deepeval`/`ragas`) and a
  committed baseline report. It needs an Azure OpenAI key.
