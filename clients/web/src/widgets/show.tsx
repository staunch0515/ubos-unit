// How the widgets of the catalogue show a value.

import type { ReactNode } from "react";
import type { Json } from "../types";
import { date, instant, isUuid, plain, short } from "../format";
import type { Names, ShowProps } from "./catalogue";

/** A text that names an object the principal may read, a principal, or neither. */
function named(text: string, names: Names): ReactNode {
  const object = names.related?.[text];
  if (object) {
    return <a href={`#/o/${object.object_id}`} title={object.label}>{short(object.title)}</a>;
  }
  const principal = names.principals?.[text];
  if (principal) return <span title={text}>{principal}</span>;
  if (isUuid(text) || text.startsWith("did:")) return <span className="mono" title={text}>{short(text)}</span>;
  return text;
}

/** Any value in words: lists by their items, maps by their members. */
export function valueText(value: Json | undefined, names: Names): ReactNode {
  if (value === null || value === undefined) return "—";
  if (typeof value === "string") return named(value, names);
  if (typeof value === "boolean") return value ? "Yes" : "No";
  if (typeof value === "number") return String(value);
  if (Array.isArray(value)) {
    if (value.length === 0) return "—";
    return value.map((item, i) => (
      <span key={i}>{i > 0 && ", "}{valueText(item, names)}</span>
    ));
  }
  return (
    <span>
      {Object.entries(value).map(([k, v], i) => (
        <span key={k}>{i > 0 && "; "}{k}: {valueText(v, names)}</span>
      ))}
    </span>
  );
}

export function TextValue({ value, names }: ShowProps): ReactNode {
  return <span>{named(plain(value), names)}</span>;
}

export function NumberValue({ value }: ShowProps): ReactNode {
  return <span className="figure">{plain(value)}</span>;
}

export function DateValue({ value }: ShowProps): ReactNode {
  const v = plain(value);
  return <time dateTime={v}>{date(v)}</time>;
}

export function InstantValue({ value }: ShowProps): ReactNode {
  const v = plain(value);
  return <time dateTime={v}>{instant(v)}</time>;
}

export function ReferenceValue({ value, names }: ShowProps): ReactNode {
  return <span>{named(plain(value), names)}</span>;
}
