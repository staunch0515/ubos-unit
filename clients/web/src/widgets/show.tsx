// How the widgets of the catalogue show a value.

import type { ReactNode } from "react";
import type { Json } from "../types";
import { date, instant, isAddress, isDate, isInstant, isUuid, plain, short, tail } from "../format";
import type { Names, ShowProps } from "./catalogue";

/** A text that names an object the principal may read, a principal, or neither. A
 *  reference the payload gives no name for — an address, an object identifier, the value
 *  of a reference field — names nothing the principal may read: every one of them is
 *  shown the same way, as not visible with the end of the reference, never as the
 *  address (the Server does not say whether the object exists). */
function named(text: string, names: Names, reference = false): ReactNode {
  const object = names.related?.[text];
  if (object) {
    return <a href={`#/o/${object.object_id}`} title={object.label}>{short(object.title)}</a>;
  }
  const principal = names.principals?.[text];
  if (principal) return <span title={text}>{principal}</span>;
  if (text.startsWith("did:")) return <span className="mono" title={text}>{short(text)}</span>;
  if (reference || isAddress(text) || isUuid(text)) {
    return <span className="unseen">(not visible) <span className="mono">{tail(text)}</span></span>;
  }
  return text;
}

/** Any value in words: lists by their items, maps by their members. A text that is an
 *  instant or a date in the canonical form is shown as the widgets of the catalogue show
 *  one — a value of a result carries no declaration, only its form. */
export function valueText(value: Json | undefined, names: Names): ReactNode {
  if (value === null || value === undefined) return "—";
  if (typeof value === "string") {
    if (isInstant(value)) return <time dateTime={value}>{instant(value)}</time>;
    if (isDate(value)) return <time dateTime={value}>{date(value)}</time>;
    return named(value, names);
  }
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
  return <span>{named(plain(value), names, true)}</span>;
}

/** A principal: the display name of the person, as the payload gives it. */
export function PrincipalValue({ value, names }: ShowProps): ReactNode {
  return <span>{named(plain(value), names)}</span>;
}
