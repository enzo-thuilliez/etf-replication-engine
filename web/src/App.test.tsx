import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import App from "./App";
import { index, securities } from "./components/fixtures";
import { mockClient } from "./test/mockClient";

describe("App", () => {
  it("loads the index and the universe, then shows the optimize workflow", async () => {
    const client = mockClient({
      getIndex: async () => ({ ok: true, value: index }),
      getSecurities: async () => ({ ok: true, value: securities }),
    });
    render(<App client={client} />);

    expect(screen.getByRole("heading", { name: "ETF Replication Engine" })).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "Optimize" })).toBeInTheDocument();
    expect(client.getIndex).toHaveBeenCalledWith("us_large_cap_30");
    expect(screen.getByRole("complementary", { name: "Agent chat" })).toBeInTheDocument();
  });

  it("says so when the API is not running", async () => {
    const client = mockClient({
      getIndex: async () => ({
        ok: false,
        error: {
          type: "unavailable",
          message: "the API answered 502: is it running (make run-api)?",
        },
      }),
      getSecurities: async () => ({ ok: true, value: securities }),
    });
    render(<App client={client} />);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "API unavailable: the API answered 502: is it running (make run-api)?",
    );
  });
});
