// The widget catalogue 1.0 (DSN-WSP-002): the widgets of the generated views of small
// packages. A payload names a widget for every field; a name this catalogue does not hold
// is rendered read-only by the generic widget and reported once.
//
//   fields   text · number · decimal · date · instant · enum · reference · principal · checkbox
//   others   status badge (status.tsx) · timeline (timeline.tsx) · action bar (actions.tsx)

import type { ReactNode } from "react";
import type { Field, Json, Related } from "../types";
import { plain, words } from "../format";
import { BooleanEdit, EnumEdit, InputEdit, NumberEdit, PrincipalEdit, ReferenceEdit } from "./edit";
import { DateValue, InstantValue, NumberValue, PrincipalValue, ReferenceValue, TextValue, valueText } from "./show";

export const CATALOGUE_VERSION = "1.0";

/** The names a payload carries beside its values: objects and principals. */
export interface Names {
  related?: Record<string, Related>;
  principals?: Record<string, string>;
}

export interface ShowProps {
  field: Field;
  value: Json | undefined;
  names: Names;
}

export interface EditProps extends ShowProps {
  onChange: (value: Json | undefined) => void;
  error?: string;
}

interface Widget {
  show: (p: ShowProps) => ReactNode;
  /** Absent: the widget shows a value and does not edit it. */
  edit?: (p: EditProps) => ReactNode;
}

const toInstant = (local: string) => (local ? `${local.length === 16 ? `${local}:00` : local}.000000Z` : "");
const fromInstant = (value: string) => value.slice(0, 19);

const CATALOGUE: Record<string, Widget> = {
  text: { show: (p) => <TextValue {...p} />, edit: (p) => <InputEdit {...p} type="text" /> },
  number: { show: (p) => <NumberValue {...p} />, edit: (p) => <NumberEdit {...p} /> },
  decimal: { show: (p) => <NumberValue {...p} />, edit: (p) => <InputEdit {...p} type="text" inputMode="decimal" /> },
  date: { show: (p) => <DateValue {...p} />, edit: (p) => <InputEdit {...p} type="date" /> },
  instant: {
    show: (p) => <InstantValue {...p} />,
    edit: (p) => <InputEdit {...p} type="datetime-local" toValue={toInstant} fromValue={fromInstant} />,
  },
  enum: { show: (p) => <span>{words(plain(p.value))}</span>, edit: (p) => <EnumEdit {...p} /> },
  reference: { show: (p) => <ReferenceValue {...p} />, edit: (p) => <ReferenceEdit {...p} /> },
  checkbox: { show: (p) => <span>{p.value === true ? "Yes" : p.value === false ? "No" : plain(p.value)}</span>, edit: (p) => <BooleanEdit {...p} /> },
  principal: { show: (p) => <PrincipalValue {...p} />, edit: (p) => <PrincipalEdit {...p} /> },
};

/** The generic widget: any value, read-only (DSN-WSP-002). */
const GENERIC: Widget = { show: (p) => <span className="generic">{valueText(p.value, p.names)}</span> };

const reported = new Set<string>();

function widgetOf(field: Field): Widget {
  const w = CATALOGUE[field.widget];
  if (w) return w;
  if (field.widget && !reported.has(field.widget)) {
    reported.add(field.widget);
    console.warn(`widget catalogue ${CATALOGUE_VERSION}: unknown widget "${field.widget}" rendered read-only`);
  }
  return GENERIC;
}

/** A value as its widget shows it; nothing for an absent value. */
export function Show(p: ShowProps): ReactNode {
  if (p.value === undefined || p.value === null || p.value === "") return <span className="empty">—</span>;
  if (p.field.masked) return <span className="mono">{plain(p.value)}</span>;
  return widgetOf(p.field).show(p);
}

/** Whether the field can be edited here: writable for the principal and a widget that edits. */
export function editable(field: Field): boolean {
  return !field.read_only && widgetOf(field).edit !== undefined;
}

/** A field of a form: its editing widget, or its value with its label when it is read-only. */
export function Edit(p: EditProps): ReactNode {
  const w = widgetOf(p.field);
  if (!p.field.read_only && w.edit) return w.edit(p);
  return (
    <div className="field">
      <span className="label">{p.field.label}</span>
      <div className="readonly"><Show {...p} /></div>
      {p.field.description && <span className="hint">{p.field.description}</span>}
    </div>
  );
}
