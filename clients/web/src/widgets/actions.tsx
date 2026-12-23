// The action bar of the catalogue: the ports of an object as the Server reports them for
// the principal (DSN-WSP-107). A port that can be called is a button; one that the state
// or a guard of the object rules out stays visible, disabled, with the reason in words;
// one the principal is not permitted is not shown.

import type { ReactNode } from "react";
import { Button, Toolbar } from "react-aria-components";
import type { Action } from "../types";
import { words } from "../format";

const REASONS: Record<string, string> = {
  state: "Not possible in the current state",
  guard: "Not possible for you on this object",
  decision: "Blocked by a rule",
};

export function ActionBar({ actions, onAction }: { actions: Action[]; onAction: (a: Action) => void }): ReactNode {
  const shown = actions.filter((a) => a.callable || a.reason !== "permission");
  if (shown.length === 0) return null;
  return (
    <Toolbar className="actions" aria-label="Actions">
      {shown.map((a) => {
        const why = a.callable ? a.description : REASONS[a.reason ?? ""] ?? "Not available";
        return (
          <span key={a.port} title={why}>
            <Button
              className={a.kind === "query" ? "button quiet" : "button"}
              isDisabled={!a.callable}
              onPress={() => onAction(a)}
              aria-description={a.callable ? undefined : why}
            >
              {words(a.label ?? a.port)}
              {a.requires_approval && <span className="tag"> needs approval</span>}
            </Button>
          </span>
        );
      })}
    </Toolbar>
  );
}
