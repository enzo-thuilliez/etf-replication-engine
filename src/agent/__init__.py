"""Agent orchestration layer (LangChain + Azure OpenAI) consuming the Rust MCP server.

- `agent.config`: settings from the environment (Azure OpenAI, MCP server command).
- `agent.tools`: the engine's three tools, from `mcp-server` over MCP stdio.
- `agent.core`: the tool-calling agent and the AGENTS.md behavior contract it follows.

See AGENTS.md for the tool and agent contracts, and PROJECT.md for the domain problem.
"""
