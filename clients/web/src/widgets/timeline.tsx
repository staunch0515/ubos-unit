// The timeline of the catalogue: the changes of an object in order, each with who, when,
// what and why (DSN-WSP-108, FR-UX-051).

import type { ReactNode } from "react";
import type { Field, HistoryItem, Json } from "../types";
import { instant, words } from "../format";
import { Show, type Names } from "./catalogue";
import { valueText } from "./show";
import { StatusBadge } from "./status";

const OPS: Record<string, string> = { added: "Created", changed: "Changed", removed: "Removed" };

export function Timeline({ items, names }: { items: HistoryItem[]; names: Names }): ReactNode {
  if (items.length === 0) return <p className="empty">No changes are recorded.</p>;
  return (
    <ol className="timeline">
      {items.map((item) => (
        <li key={item.commit_id}>
          <div className="when">
            <time dateTime={item.at}>{instant(item.at)}</time>
          </div>
          <div className="what">
            <p>
              <strong>{OPS[item.op] ?? words(item.op)}</strong>
              {item.by && <> by {valueText(item.by, names)}</>}
              {item.state && item.state.from !== item.state.to && (
                <>
                  {" · "}
                  {item.state.from && <><StatusBadge state={item.state.from} /> → </>}
                  <StatusBadge state={item.state.to ?? undefined} />
                </>
              )}
            </p>
            {item.approvals?.map((a) => (
              <p key={a.approver + a.at} className="approval">
                {a.decision === "approve" ? "Approved" : words(a.decision)} by {valueText(a.approver, names)}
              </p>
            ))}
            {(item.message || item.reason) && (
              <p className="hint">{[item.message, item.reason].filter(Boolean).join(" — ")}</p>
            )}
            {item.changes && item.changes.length > 0 && (
              <table className="changes">
                <caption className="sr-only">Changed fields</caption>
                <thead>
                  <tr><th scope="col">Field</th><th scope="col">Before</th><th scope="col">After</th></tr>
                </thead>
                <tbody>
                  {item.changes.map((c) => {
                    // a change of the whole field is shown by the widget of the field
                    const whole = c.path === `/${c.field}`;
                    const field: Field = {
                      name: c.field, label: c.label, type: c.type, widget: whole ? c.widget : "", required: false, read_only: true,
                    };
                    const show = (v: Json | undefined) =>
                      whole && !Array.isArray(v) ? <Show field={field} value={v} names={names} /> : valueText(v, names);
                    return (
                      <tr key={c.path}>
                        <th scope="row">{c.label}</th>
                        <td>{show(c.old)}</td>
                        <td>{show(c.new)}</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            )}
          </div>
        </li>
      ))}
    </ol>
  );
}
