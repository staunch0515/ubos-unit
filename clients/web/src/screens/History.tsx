// The history of an object: its changes as a timeline (DSN-WSP-108).

import type { ReactNode } from "react";
import { useApi } from "../context";
import { short } from "../format";
import { useLoad } from "../hooks";
import type { History } from "../types";
import { StatusBadge } from "../widgets/status";
import { Timeline } from "../widgets/timeline";
import { Failure, Loading, PageHead } from "./parts";

export function HistoryScreen({ object }: { object: string }): ReactNode {
  const api = useApi();
  const history = useLoad<History>(() => api.history(object), object);
  if (history.error) return <Failure error={history.error} />;
  const h = history.data;
  if (!h) return <Loading />;
  return (
    <section aria-labelledby="history-title">
      <PageHead
        over={<><a href={`#/c/${encodeURIComponent(h.class)}`}>{h.label}</a> · <a href={`#/o/${object}`}>{short(h.title ?? "")}</a></>}
        title={<><span id="history-title">History</span> <StatusBadge state={h.state} /></>}
      >
        <a className="button quiet" href={`#/o/${object}`}>Back to the record</a>
      </PageHead>
      <div className="frame pad">
        <Timeline items={[...h.items].reverse()} names={h} />
      </div>
    </section>
  );
}
