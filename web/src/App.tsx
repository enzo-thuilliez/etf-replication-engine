import { useEffect, useState } from "react";
import { api as defaultClient, describeError, type ApiClient, type ApiError } from "./api/client";
import { ChatPanel } from "./components/ChatPanel";
import { OptimizeWorkflow } from "./components/OptimizeWorkflow";
import type { IndexResponse } from "./types/IndexResponse";
import type { Security } from "./types/Security";

/** The one index v0 ships (docs/SPECS.md §3). */
export const INDEX_ID = "us_large_cap_30";

type Dataset =
  | { status: "loading" }
  | { status: "ready"; index: IndexResponse; securities: Security[] }
  | { status: "failed"; error: ApiError };

export default function App({ client = defaultClient }: { client?: ApiClient }) {
  const [dataset, setDataset] = useState<Dataset>({ status: "loading" });

  useEffect(() => {
    let current = true;
    Promise.all([client.getIndex(INDEX_ID), client.getSecurities()]).then(([index, securities]) => {
      if (!current) return;
      if (!index.ok) {
        setDataset({ status: "failed", error: index.error });
      } else if (!securities.ok) {
        setDataset({ status: "failed", error: securities.error });
      } else {
        setDataset({ status: "ready", index: index.value, securities: securities.value });
      }
    });
    return () => {
      current = false;
    };
  }, [client]);

  return (
    <div className="layout">
      <main>
        <h1>ETF Replication Engine</h1>
        {dataset.status === "loading" && <p>Loading the index…</p>}
        {dataset.status === "failed" && <p role="alert">{describeError(dataset.error)}</p>}
        {dataset.status === "ready" && (
          <OptimizeWorkflow index={dataset.index} securities={dataset.securities} client={client} />
        )}
      </main>
      <ChatPanel />
    </div>
  );
}
