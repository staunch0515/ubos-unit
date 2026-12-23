// The form of an object: a new object of a class, or the change of an object the
// principal may update (DSN-WSP-104). Only the values that were changed are sent.

import { useCallback, type ReactNode } from "react";
import { useApi } from "../context";
import { short } from "../format";
import { go, useLoad } from "../hooks";
import type { Values, ViewPayload } from "../types";
import { FieldsForm } from "./FieldsForm";
import { Failure, Loading, PageHead } from "./parts";

export function FormScreen({ cls, object }: { cls?: string; object?: string }): ReactNode {
  const api = useApi();
  const form = useLoad<ViewPayload>(
    () => (object ? api.view(object, "form") : api.newForm(cls ?? "")),
    object ?? cls ?? "",
  );
  const check = useCallback(
    async (values: Values) =>
      (await (object ? api.view(object, "form", values) : api.newForm(cls ?? "", values))).errors ?? [],
    [api, cls, object],
  );
  if (form.error) return <Failure error={form.error} />;
  const p = form.data;
  if (!p) return <Loading />;
  const back = object ? `/o/${object}` : `/c/${encodeURIComponent(p.class)}`;
  const may = object ? p.permissions.update : p.permissions.create;
  return (
    <section aria-labelledby="form-title">
      <PageHead
        over={<a href={`#/c/${encodeURIComponent(p.class)}`}>{p.label}</a>}
        title={<span id="form-title">{object ? `Edit ${short(p.title ?? p.slug ?? "")}` : `New ${p.label.toLowerCase()}`}</span>}
      />
      <FieldsForm
        fields={p.fields}
        initial={p.data}
        names={p}
        check={check}
        submit={async (values) => {
          const saved = await api.save(object ? { object } : { class: p.class }, values);
          go(`/o/${saved.object_id}`);
        }}
        submitLabel="Save"
        onCancel={() => go(back)}
        disabled={may ? undefined : "You are not permitted to change this."}
      />
    </section>
  );
}
