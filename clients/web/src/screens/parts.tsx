// Parts the screens share.

import type { ReactNode } from "react";
import type { Field, FieldError, Values } from "../types";
import { Show, type Names } from "../widgets/catalogue";

export function Loading(): ReactNode {
  return <p className="hint" role="status">Loading…</p>;
}

export function Failure({ error }: { error: Error }): ReactNode {
  return <p className="error" role="alert">{error.message}</p>;
}

interface HeadProps {
  /** Where the page is: the class, the object. */
  over?: ReactNode;
  title: ReactNode;
  /** What the page shows, in a sentence. */
  lead?: string;
  children?: ReactNode;
}

export function PageHead({ over, title, lead, children }: HeadProps): ReactNode {
  return (
    <header className="page-head">
      <div>
        {over && <p className="label">{over}</p>}
        <h1>{title}</h1>
        {lead && <p className="lead">{lead}</p>}
      </div>
      {children && <div className="page-tools">{children}</div>}
    </header>
  );
}

/** The fields of an object as a list of labels and values. */
export function Fields({ fields, data, names }: { fields: Field[]; data: Values; names: Names }): ReactNode {
  return (
    <dl className="fields">
      {fields.map((f) => (
        <div key={f.name}>
          <dt title={f.description}>{f.label}</dt>
          <dd><Show field={f} value={data[f.name]} names={names} /></dd>
        </div>
      ))}
    </dl>
  );
}

/** An error as a page says it: its message and what the refusal states besides. */
export function said(e: FieldError): string {
  const stated = Object.entries(e.details ?? {}).map(([k, v]) => `${k.replace(/_/g, " ")}: ${String(v)}`);
  return stated.length === 0 ? e.message : `${e.message} (${stated.join(", ")})`;
}

/** The errors of a form that belong to no field of it. */
export function FormErrors({ errors, fields }: { errors: FieldError[]; fields: Field[] }): ReactNode {
  const known = new Set(fields.map((f) => f.name));
  const general = errors.filter((e) => e.field === null || !known.has(e.field));
  if (general.length === 0) return null;
  return (
    <div className="error banner" role="alert">
      {general.map((e, i) => <p key={i}>{said(e)}</p>)}
    </div>
  );
}

/** The first error of each field. */
export function byField(errors: FieldError[] | undefined): Record<string, string> {
  const out: Record<string, string> = {};
  for (const e of errors ?? []) {
    if (e.field && e.severity !== "warning" && !(e.field in out)) out[e.field] = said(e);
  }
  return out;
}
