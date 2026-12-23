// The form of a port of an object: its parameters as fields, checked by the Server while
// they are typed, and its execution (DSN-WSP-104, -107). A call the rules of the
// organisation hold for approval is answered with a pending change: the screen says so.

import { useCallback, useState, type ReactNode } from "react";
import { useApi } from "../context";
import { go, useLoad } from "../hooks";
import { plain, short, words } from "../format";
import type { Executed, PortForm, Values } from "../types";
import { FieldsForm } from "./FieldsForm";
import { Failure, Loading, PageHead } from "./parts";

function given(values: Values): Values {
  return Object.fromEntries(Object.entries(values).filter(([, v]) => v !== null && v !== ""));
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
  const head = (
    <PageHead
      over={<><a href={`#/c/${encodeURIComponent(p.class)}`}>{p.label}</a> · <a href={`#/o/${object}`}>{short(p.title ?? "")}</a></>}
      title={<span id="port-title">{words(p.port)}</span>}
      lead={done ? undefined : p.description}
    />
  );
  if (done) {
    const result = done.result;
    const made = result !== null && typeof result === "object" && !Array.isArray(result) && typeof result.object_id === "string"
      ? result.object_id
      : undefined;
    return (
      <section aria-labelledby="port-title">
        {head}
        <div className="frame pad" role="status">
          <p className="done">
            {done.pending ? "Sent. It waits for approval." : "Done."}
          </p>
          {!made && result !== undefined && result !== null && typeof result !== "object" && (
            <p>Result: {words(plain(result))}</p>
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
        submitLabel={p.requires_approval ? `${words(p.port)} (needs approval)` : words(p.port)}
        onCancel={() => go(`/o/${object}`)}
        disabled={p.available ? undefined : "This is not possible now."}
      />
    </section>
  );
}
