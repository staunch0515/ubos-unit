// How the widgets of the catalogue edit a value: React Aria fields, each with its label,
// its description and the error the Server reports for it (DSN-WSP-104). The Server
// validates; the fields carry `aria-required` and `aria-invalid` and block nothing.

import { useContext, useEffect, useState, type ReactNode } from "react";
import {
  Button, ComboBox, FieldError, Group, Input, Label, ListBox, ListBoxItem, NumberField, Popover, Select,
  SelectValue, Text, TextField,
} from "react-aria-components";
import { ApiContext, FormContext } from "../context";
import { plain, short, words } from "../format";
import type { EditProps } from "./catalogue";

function Caption({ p }: { p: EditProps }): ReactNode {
  return (
    <Label>
      {p.field.label}
      {p.field.required && <span className="required" aria-hidden="true"> *</span>}
    </Label>
  );
}

function Notes({ p }: { p: EditProps }): ReactNode {
  return (
    <>
      {p.field.description && <Text slot="description" className="hint">{p.field.description}</Text>}
      <FieldError className="error">{p.error}</FieldError>
    </>
  );
}

interface InputProps extends EditProps {
  type: string;
  inputMode?: "decimal";
  toValue?: (text: string) => string;
  fromValue?: (value: string) => string;
}

export function InputEdit(p: InputProps): ReactNode {
  const text = plain(p.value);
  return (
    <TextField
      className="field"
      name={p.field.name}
      value={p.fromValue ? p.fromValue(text) : text}
      onChange={(t) => p.onChange(t === "" ? undefined : p.toValue ? p.toValue(t) : t)}
      isRequired={p.field.required}
      isInvalid={!!p.error}
      validationBehavior="aria"
    >
      <Caption p={p} />
      <Input type={p.type} inputMode={p.inputMode} />
      <Notes p={p} />
    </TextField>
  );
}

export function NumberEdit(p: EditProps): ReactNode {
  return (
    <NumberField
      className="field"
      name={p.field.name}
      value={typeof p.value === "number" ? p.value : NaN}
      onChange={(n) => p.onChange(Number.isNaN(n) ? undefined : n)}
      formatOptions={{ maximumFractionDigits: 0, useGrouping: false }}
      minValue={p.field.constraints?.min}
      maxValue={p.field.constraints?.max}
      isRequired={p.field.required}
      isInvalid={!!p.error}
      validationBehavior="aria"
    >
      <Caption p={p} />
      <Group className="number">
        <Button slot="decrement" aria-label={`Decrease ${p.field.label}`}>−</Button>
        <Input />
        <Button slot="increment" aria-label={`Increase ${p.field.label}`}>+</Button>
      </Group>
      <Notes p={p} />
    </NumberField>
  );
}

const NONE = "\u0000none";

export function EnumEdit(p: EditProps): ReactNode {
  const options = (p.field.constraints?.allowed_values ?? []).map(plain);
  // a field that declares a default always has a value: the form starts from the default
  // (FieldsForm) and the list offers no empty choice beside the values of the field
  const preset = p.field.default !== undefined && p.field.default !== null;
  return (
    <Select
      className="field"
      name={p.field.name}
      selectedKey={p.value === undefined || p.value === null ? null : plain(p.value)}
      onSelectionChange={(k) => p.onChange(k === null || k === NONE ? undefined : String(k))}
      placeholder="Choose"
      isRequired={p.field.required}
      isInvalid={!!p.error}
      validationBehavior="aria"
    >
      <Caption p={p} />
      <Button className="select">
        <SelectValue />
        <span aria-hidden="true">▾</span>
      </Button>
      <Notes p={p} />
      <Popover className="popover">
        <ListBox>
          {!p.field.required && !preset && <ListBoxItem id={NONE} textValue="None">—</ListBoxItem>}
          {options.map((o) => (
            <ListBoxItem key={o} id={o} textValue={words(o)}>{words(o)}</ListBoxItem>
          ))}
        </ListBox>
      </Popover>
    </Select>
  );
}

/** A yes-or-no value (the widget `checkbox`): chosen, not ticked, so that "no" is a value
 *  the form sends and differs from a value nobody gave; an optional field without a
 *  default also offers the empty choice. */
export function BooleanEdit(p: EditProps): ReactNode {
  const preset = p.field.default !== undefined && p.field.default !== null;
  return (
    <Select
      className="field"
      name={p.field.name}
      selectedKey={p.value === true ? "yes" : p.value === false ? "no" : null}
      onSelectionChange={(k) => p.onChange(k === "yes" ? true : k === "no" ? false : undefined)}
      placeholder="Choose"
      isRequired={p.field.required}
      isInvalid={!!p.error}
      validationBehavior="aria"
    >
      <Caption p={p} />
      <Button className="select">
        <SelectValue />
        <span aria-hidden="true">▾</span>
      </Button>
      <Notes p={p} />
      <Popover className="popover">
        <ListBox>
          {!p.field.required && !preset && <ListBoxItem id={NONE} textValue="None">—</ListBoxItem>}
          <ListBoxItem id="yes" textValue="Yes">Yes</ListBoxItem>
          <ListBoxItem id="no" textValue="No">No</ListBoxItem>
        </ListBox>
      </Popover>
    </Select>
  );
}

/** The reference picker: the objects of the target class the principal may read. */
export function ReferenceEdit(p: EditProps): ReactNode {
  const api = useContext(ApiContext);
  const target = p.field.constraints?.target_class;
  const [options, setOptions] = useState<{ id: string; title: string }[]>([]);
  useEffect(() => {
    if (!api || !target) return;
    let current = true;
    api.list(target).then(
      (l) => current && setOptions(l.rows.map((r) => ({
        id: `ubos://${api.vae}/${r.class}/${r.slug ?? r.object_id}`,
        title: r.title ?? r.slug ?? r.object_id,
      }))),
      () => undefined,
    );
    return () => {
      current = false;
    };
  }, [api, target]);
  return (
    <ComboBox
      className="field"
      name={p.field.name}
      selectedKey={typeof p.value === "string" ? p.value : null}
      onSelectionChange={(k) => p.onChange(k === null ? undefined : String(k))}
      defaultItems={options}
      isRequired={p.field.required}
      isInvalid={!!p.error}
      validationBehavior="aria"
      menuTrigger="focus"
    >
      <Caption p={p} />
      <Group className="combo">
        <Input placeholder={target ? `Search ${words(target).toLowerCase()}` : undefined} />
        <Button aria-label={`Show the options of ${p.field.label}`}>▾</Button>
      </Group>
      <Notes p={p} />
      <Popover className="popover">
        <ListBox<{ id: string; title: string }>>
          {(o) => <ListBoxItem id={o.id} textValue={o.title}>{o.title}</ListBoxItem>}
        </ListBox>
      </Popover>
    </ComboBox>
  );
}

/** The principal picker: a person of the organisation, chosen by name among those the
 *  Server reports for the field (IF-NOD-079). The value is the principal; nobody types
 *  an identifier. A form that names no source of people edits the value as a text. */
export function PrincipalEdit(p: EditProps): ReactNode {
  const { people } = useContext(FormContext);
  const name = p.field.name;
  const [options, setOptions] = useState<{ id: string; title: string }[]>();
  useEffect(() => {
    if (!people) return;
    let current = true;
    people(name).then(
      (items) => current && setOptions(items.map((i) => ({ id: i.principal, title: i.name ?? short(i.principal) }))),
      () => current && setOptions([]),
    );
    return () => {
      current = false;
    };
  }, [people, name]);
  if (!people) return <InputEdit {...p} type="text" />;
  return (
    <ComboBox
      className="field"
      name={name}
      selectedKey={typeof p.value === "string" ? p.value : null}
      onSelectionChange={(k) => p.onChange(k === null ? undefined : String(k))}
      defaultItems={options ?? []}
      isRequired={p.field.required}
      isInvalid={!!p.error}
      validationBehavior="aria"
      menuTrigger="focus"
      // the list opens before the people have arrived, and says so
      allowsEmptyCollection
    >
      <Caption p={p} />
      <Group className="combo">
        <Input placeholder="Search a person" />
        <Button aria-label={`Show the people for ${p.field.label}`}>▾</Button>
      </Group>
      <Notes p={p} />
      <Popover className="popover">
        <ListBox<{ id: string; title: string }>
          renderEmptyState={() => <span className="hint pad">{options === undefined ? "Loading…" : "Nobody to choose."}</span>}
        >
          {(o) => <ListBoxItem id={o.id} textValue={o.title}>{o.title}</ListBoxItem>}
        </ListBox>
      </Popover>
    </ComboBox>
  );
}
