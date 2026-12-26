// The form of a port of an object: its parameters as fields, checked by the Server while
// they are typed, and its execution (DSN-WSP-104, -107). A call the rules of the
// organisation hold for approval is answered with a pending change: the screen says so.
// A query that answers nothing says "No result." — "Done." is said of a command.

import { useCallback, useState, type ReactNode } from "react";
import { useApi } from "../context";
import { go, useLoad } from "../hooks";
import { short, words } from "../format";
import type { Executed, Json, PortForm, Values } from "../types";
import { valueText } from "../widgets/show";
import type { Names } from "../widgets/catalogue";
import { FieldsForm } from "./FieldsForm";
import { Failure, Loading, PageHead } from "./parts";

function given(values: Values): Values {
  return Object.fromEntries(Object.entries(values).filter(([, v]) => v !== null && v !== ""));
}

function isMap(value: Json): value is { [key: string]: Json } {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

/** The result of a port: a value in words, the members of a map as a list of names and
 *  values, the items of a list one below the other. A map that only wraps another one is
 *  shown as the inner one. */
function Result({ value, names }: { value: Json; names: Names }): ReactNode {
  if (Array.isArray(value) && value.length > 0) {
    return (
      <ol className="result-list">
        {value.map((item, i) => <li key={i}><Result value={item} names={names} /></li>)}
      </ol>
    );
  }
  if (isMap(value)) {
    const members = Object.entries(value);
    const only = members.length === 1 ? members[0]?.[1] : undefined;
    if (only !== undefined && isMap(only)) return <Result value={only} names={names} />;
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
              <Result value={result} names={done} />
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
        submit={async (values) => setDone(await api.execute(object, port, given(values)))}
        submitLabel={p.requires_approval ? `${name} (needs approval)` : name}
        onCancel={() => go(`/o/${object}`)}
        disabled={p.available ? undefined : "This is not possible now."}
      />
    </section>
  );
}
