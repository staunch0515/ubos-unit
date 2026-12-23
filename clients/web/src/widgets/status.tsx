// The status badge of the catalogue: the lifecycle state of an object as a text badge
// (DSN-WSP-214). States the design system names take its colour and mark; a state of a
// package is shown by its name, neutrally — never by colour alone.

import type { ReactNode } from "react";
import { words } from "../format";
import { stateStyle } from "../theme";

export function StatusBadge({ state }: { state?: string }): ReactNode {
  if (!state) return null;
  const { colour, mark } = stateStyle(state);
  return <span className={`badge badge-${colour}${mark ? ` mark-${mark}` : ""}`}>{words(state)}</span>;
}
