// The detail of an object: its fields as the principal may see them, its state and its
// action bar (DSN-WSP-107).

import type { ReactNode } from "react";
import { useApi } from "../context";
import { short } from "../format";
import { go, useLoad } from "../hooks";
import type { ViewPayload } from "../types";
import { ActionBar } from "../widgets/actions";
import { StatusBadge } from "../widgets/status";
import { Failure, Fields, Loading, PageHead } from "./parts";

export function DetailScreen({ object }: { object: string }): ReactNode {
  const api = useApi();
  const view = useLoad<ViewPayload>(() => api.view(object), object);
  if (view.error) return <Failure error={view.error} />;
  const p = view.data;
  if (!p) return <Loading />;
  const sections = p.view.layout?.sections ?? [];
  const placed = new Set(sections.flatMap((s) => s.fields));
  const rest = p.fields.filter((f) => !placed.has(f.name));
  return (
    <article aria-labelledby="detail-title">
      <PageHead
        over={<a href={`#/c/${encodeURIComponent(p.class)}`}>{p.label}</a>}
        title={<><span id="detail-title">{short(p.title ?? p.slug ?? "")}</span> <StatusBadge state={p.state} /></>}
      >
        {p.permissions.update && <a className="button" href={`#/o/${object}/edit`}>Edit</a>}
        <a className="button quiet" href={`#/o/${object}/history`}>History</a>
      </PageHead>
      <ActionBar actions={p.actions} onAction={(a) => go(`/o/${object}/do/${encodeURIComponent(a.port)}`)} />
      {sections.length > 1
        ? sections.map((s) => (
          <section key={s.name} className="frame pad">
            <h2 className="label">{s.name}</h2>
            <Fields fields={p.fields.filter((f) => s.fields.includes(f.name))} data={p.data} names={p} />
          </section>
        ))
        : <section className="frame pad"><Fields fields={p.fields} data={p.data} names={p} /></section>}
      {sections.length > 1 && rest.length > 0 && (
        <section className="frame pad"><Fields fields={rest} data={p.data} names={p} /></section>
      )}
    </article>
  );
}
