// A form over the fields of a payload: the values are held here, checked by the Server
// while they are typed (the errors come back per field, DSN-WSP-104) and sent when the
// form is submitted. A field shows its error once it was touched or the form was sent.

import { useEffect, useMemo, useRef, useState, type FormEvent, type ReactNode } from "react";
import { Button, Form } from "react-aria-components";
import { ApiError } from "../api";
import { FormContext, type FormSources } from "../context";
import { useDebounced } from "../hooks";
import type { Field, FieldError, Json, Values } from "../types";
import { Edit, editable, type Names } from "../widgets/catalogue";
import { byField, FormErrors } from "./parts";

interface Props {
  fields: Field[];
  /** The values the form starts from. */
  initial: Values;
  names: Names;
  /** The errors of the values, from the Server. */
  check: (values: Values) => Promise<FieldError[]>;
  submit: (values: Values) => Promise<void>;
  submitLabel: string;
  onCancel: () => void;
  disabled?: string;
  /** The people a field that picks a person can name, by the name of the field. */
  people?: FormSources["people"];
}

export function FieldsForm(p: Props): ReactNode {
  const [values, setValues] = useState<Values>({});
  const [touched, setTouched] = useState<Set<string>>(new Set());
  const [errors, setErrors] = useState<FieldError[]>([]);
  const [sent, setSent] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string>();
  const late = useDebounced(values, 300);
  const turn = useRef(0);
  const { check, people } = p;
  const sources = useMemo<FormSources>(() => ({ people }), [people]);

  // live validation: the latest answer wins
  useEffect(() => {
    if (Object.keys(late).length === 0) return;
    const mine = ++turn.current;
    check(late).then((e) => mine === turn.current && setErrors(e), () => undefined);
  }, [late, check]);

  const set = (name: string, value: Json | undefined) => {
    setValues((v) => ({ ...v, [name]: value === undefined ? null : value }));
    setTouched((t) => new Set(t).add(name));
  };

  // a field without a value starts from the default its declaration gives; what the form
  // shows is what it sends
  const preset: Values = {};
  for (const f of p.fields) {
    const stored = p.initial[f.name];
    if (editable(f) && f.default !== undefined && f.default !== null && (stored === undefined || stored === null)) {
      preset[f.name] = f.default;
    }
  }

  const send = (e: FormEvent) => {
    e.preventDefault();
    setSent(true);
    setBusy(true);
    setFailure(undefined);
    turn.current++;
    p.submit({ ...preset, ...values }).catch((err: unknown) => {
      setBusy(false);
      if (err instanceof ApiError && err.errors.length > 0) setErrors(err.errors);
      else setFailure(err instanceof Error ? err.message : "The request failed.");
    });
  };

  // the button that leaves the form is "Cancel" — unless that is what the button that
  // sends it is called (an action whose label is Cancel): then it is "Back"
  const leave = /^cancel\b/i.test(p.submitLabel.trim()) ? "Back" : "Cancel";
  const perField = byField(errors);
  const general = sent ? errors : errors.filter((e) => e.field === null);
  return (
    <Form className="frame pad form" onSubmit={send}>
      {p.disabled && <p className="error banner" role="alert">{p.disabled}</p>}
      {failure && <p className="error banner" role="alert">{failure}</p>}
      <FormErrors errors={general} fields={p.fields.filter(editable)} />
      <FormContext.Provider value={sources}>
        <div className="form-grid">
          {p.fields.map((f) => (
            <Edit
              key={f.name}
              field={f}
              names={p.names}
              value={f.name in values ? values[f.name] : f.name in preset ? preset[f.name] : p.initial[f.name]}
              onChange={(v) => set(f.name, v)}
              error={sent || touched.has(f.name) ? perField[f.name] : undefined}
            />
          ))}
        </div>
      </FormContext.Provider>
      {p.fields.length === 0 && <p className="hint">Nothing needs to be filled in.</p>}
      <div className="form-foot">
        <Button className="button primary" type="submit" isDisabled={busy || !!p.disabled}>
          {busy ? "Sending…" : p.submitLabel}
        </Button>
        <Button className="button quiet" onPress={p.onCancel}>{leave}</Button>
        {p.fields.some((f) => f.required && editable(f)) && <span className="hint">* required</span>}
      </div>
    </Form>
  );
}
