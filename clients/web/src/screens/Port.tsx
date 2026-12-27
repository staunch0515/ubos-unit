// The form of a port of an object: its parameters as fields, checked by the Server while
// they are typed, and its execution (DSN-WSP-104, -107). A call the rules of the
// organisation hold for approval is answered with a pending change: the screen says so.
// A query that answers nothing says "No result." — "Done." is said of a command.
//
// The result is shown whatever its shape. A list of records of one shape — maps with the
// same members, each a plain value — is a table: its columns are the fields of the shape
// the port declares for its result (`result_fields` of the form), each shown by its widget
// under its label, else the members of the records under their names.

import { useCallback, useState, type ReactNode } from "react";
import { useApi } from "../context";
import { go, useLoad } from "../hooks";
import { short, words } from "../format";
import type { Executed, Field, Json, PortForm, Values } from "../types";
import { valueText } from "../widgets/show";
import { Show, type Names } from "../widgets/catalogue";
import { FieldsForm } from "./FieldsForm";
import { Failure, Loading, PageHead } from "./parts";

function given(values: Values): Values {
  return Object.fromEntries(Object.entries(values).filter(([, v]) => v !== null && v !== ""));
}

function isMap(value: Json): value is { [key: string]: Json } {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

type Record_ = { [key: string]: Json };

/** The items of a list as records of one shape: every item a map with the members of the
 *  first one, each a plain value or a list of plain values. Null when they are not. */
function records(items: Json[]): Record_[] | null {
  const first = items[0];
  if (first === undefined || !isMap(first)) return null;
  const keys = Object.keys(first);
  if (keys.length === 0) return null;
  const simple = (v: Json): boolean => v === null || typeof v !== "object" || (Array.isArray(v) && v.every((x) => x === null || typeof x !== "object"));
  const alike = (item: Json): item is Record_ =>
    isMap(item) && Object.keys(item).length === keys.length && keys.every((k) => k in item && simple(item[k] ?? null));
  return items.every(alike) ? (items as Record_[]) : null;
}

/** Records of one shape as a table. With a declared shape the columns are its fields that
 *  the records hold, in its order; else the members of the records in their order. A
 *  column no record has a value for is left out. */
function Records({ rows, shape, names }: { rows: Record_[]; shape?: Field[]; names: Names }): ReactNode {
  const keys = Object.keys(rows[0] ?? {});
  const declared = (shape ?? []).filter((f) => keys.includes(f.name));
  const columns: { key: string; field?: Field }[] = declared.length > 0
    ? declared.map((f) => ({ key: f.name, field: f }))
    : keys.map((k) => ({ key: k }));
  const held = columns.filter((c) => rows.some((r) => {
    const v = r[c.key];
    return v !== undefined && v !== null && v !== "";
  }));
  return (
    <>
      <div className="records">
        <table className="grid">
        <thead>
          <tr>{held.map((c) => <th key={c.key} scope="col" title={c.field?.description}>{c.field?.label ?? words(c.key)}</th>)}</tr>
        </thead>
        <tbody>
          {rows.map((r, i) => (
            <tr key={i}>
              {held.map((c) => {
                const v = r[c.key];
                const figure = typeof v === "number";
                return (
                  <td key={c.key} className={figure ? "figure" : undefined}>
                    {c.field ? <Show field={c.field} value={v} names={names} /> : v === null || v === undefined || v === "" ? <span className="empty">—</span> : valueText(v, names)}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
        </table>
      </div>
      <p className="hint foot">{rows.length} shown</p>
    </>
  );
}

/** The result of a port: a value in words, the members of a map as a list of names and
 *  values, a list of records of one shape as a table, the items of any other list one
 *  below the other. A map that only wraps another one is shown as the inner one. */
function Result({ value, names, shape }: { value: Json; names: Names; shape?: Field[] }): ReactNode {
  if (Array.isArray(value) && value.length > 0) {
    const rows = records(value);
    if (rows) return <Records rows={rows} shape={shape} names={names} />;
    return (
      <ol className="result-list">
        {value.map((item, i) => <li key={i}><Result value={item} names={names} /></li>)}
      </ol>
    );
  }
  if (isMap(value)) {
    const members = Object.entries(value);
    const only = members.length === 1 ? members[0]?.[1] : undefined;
    if (only !== undefined && (isMap(only) || (Array.isArray(only) && records(only)))) return <Result value={only} names={names} shape={shape} />;
    return (
      <dl className="fields">
        {members.map(([k, v]) => (
          <div key={k}>
            <dt>{words(k)}</dt>
            <dd>{isMap(v) ? <Result value={v} names={names} /> : valueText(v, names)}</dd>
          </div>
        ))}
      </dl>
    );
  }
  return <span>{typeof value === "string" && /^[a-z][a-z0-9_]*$/.test(value) ? words(value) : valueText(value, names)}</span>;
}

export function PortScreen({ object, port }: { object: string; port: string }): ReactNode {
  const api = useApi();
  const form = useLoad<PortForm>(() => api.port(object, port), `${object}/${port}`);
  const [done, setDone] = useState<Executed>();
  const check = useCallback(
    async (values: Values) => (await api.port(object, port, given(values))).errors ?? [],
    [api, object, port],
  );
  const people = useCallback(
    async (parameter: string) => (await api.people(object, port, parameter)).items,
    [api, object, port],
  );
  if (form.error) return <Failure error={form.error} />;
  const p = form.data;
  if (!p) return <Loading />;
  const name = words(p.port_label ?? p.port);
  const head = (
    <PageHead
      over={<><a href={`#/c/${encodeURIComponent(p.class)}`}>{p.label}</a> · <a href={`#/o/${object}`}>{short(p.title ?? "")}</a></>}
      title={<span id="port-title">{name}</span>}
      lead={done ? undefined : p.description}
    />
  );
  if (done) {
    const result = done.result;
    const empty = result === undefined || result === null || (Array.isArray(result) && result.length === 0);
    const made = result !== null && typeof result === "object" && !Array.isArray(result) && typeof result.object_id === "string"
      ? result.object_id
      : undefined;
    return (
      <section aria-labelledby="port-title">
        {head}
        <div className="frame pad" role="status">
          <p className="done">
            {done.pending ? "Sent. It waits for approval." : p.kind === "query" && empty ? "No result." : "Done."}
          </p>
          {!made && !empty && (
            <div className="result" aria-label="Result">
              {typeof result !== "object" && <span className="label">Result: </span>}
              <Result value={result} names={done} shape={p.result_fields} />
            </div>
          )}
          <p className="form-foot">
            {made && <a className="button primary" href={`#/o/${made}`}>Open the result</a>}
            <a className={made ? "button" : "button primary"} href={`#/o/${object}`}>Back to {short(p.title ?? "the record")}</a>
            <a className="button quiet" href="#/inbox">Inbox</a>
          </p>
        </div>
      </section>
    );
  }
  return (
    <section aria-labelledby="port-title">
      {head}
      <FieldsForm
        fields={p.fields}
        initial={{}}
        names={p}
        check={check}
        people={people}
        submit={async (values) => setDone(await api.execute(object, port, given(values)))}
        submitLabel={p.requires_approval ? `${name} (needs approval)` : name}
        onCancel={() => go(`/o/${object}`)}
        disabled={p.available ? undefined : "This is not possible now."}
      />
    </section>
  );
}
