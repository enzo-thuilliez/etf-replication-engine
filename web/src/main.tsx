import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";

// TODO(#47-#51): wire up the dashboard (basket composition, tracking-error panel, optimize and
// rebalance workflow) and the chat panel shell.
const root = document.getElementById("root");
if (root === null) {
  throw new Error("index.html has no #root element");
}
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
