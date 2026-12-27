// The contract of the route group /api/v1/ui/{vae} of the Server (IF-NOD-071 … IF-NOD-078).
// The client knows these shapes and nothing of any business package.

export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
export type Values = Record<string, Json>;

/** A field of a view, or a parameter of a port, with its state for the principal. */
export interface Field {
  name: string;
  type: string;
  label: string;
  required: boolean;
  read_only: boolean;
  /** The name of the widget in the catalogue (DSN-WSP-002). */
  widget: string;
  description?: string;
  constraints?: { allowed_values?: Json[]; min?: number; max?: number; target_class?: string } & Values;
  default?: Json;
  masked?: string;
}

/** An object a value names, as far as the principal may read it. */
export interface Related {
  object_id: string;
  class: string;
  label: string;
  slug: string;
  title: string;
  state?: string;
}

export interface Action {
  port: string;
  /** The label of the port, where its declaration gives one; else its name. */
  label?: string;
  kind: string;
  available: boolean;
  /** Available, or stored as a pending change until it is approved. */
  callable: boolean;
  requires_approval?: boolean;
  /** Why it is not available: state, permission, guard, decision. */
  reason?: string;
  params: number;
  description?: string;
  to?: string;
}

export interface FieldError {
  field: string | null;
  code: string;
  severity: string;
  message: string;
  /** What the refusal states besides its message (for example `requested`, `available`). */
  details?: Record<string, string | number | boolean>;
}

interface Named {
  principals?: Record<string, string>;
  related?: Record<string, Related>;
}

export interface ViewPayload extends Named {
  class: string;
  /** A mode of the standard (STD-CLS-023): `view`, `edit`, `create`, `list`, `card` or `print`. */
  mode: string;
  label: string;
  description?: string;
  object_id?: string;
  version_hash?: string;
  title?: string;
  slug?: string;
  state?: string;
  view: { layout?: { sections?: { name: string; fields: string[] }[] } };
  fields: Field[];
  data: Values;
  actions: Action[];
  permissions: { read?: boolean; update?: boolean; create?: boolean };
  errors?: FieldError[];
}

export interface Row {
  object_id: string;
  class: string;
  data: Values;
  title?: string;
  slug?: string;
  state?: string;
}

export interface ListPayload extends Named {
  class: string;
  label: string;
  description?: string;
  fields: Field[];
  rows: Row[];
  cursor?: string;
  permissions: { create?: boolean };
}

export interface PortForm extends Named {
  object_id: string;
  class: string;
  label: string;
  title?: string;
  port: string;
  port_label?: string;
  kind: string;
  description?: string;
  fields: Field[];
  /** The shape of the records of the result, where the port declares it (`ui.result`). */
  result_fields?: Field[];
  available: boolean;
  requires_approval?: boolean;
  reason?: string;
  errors?: FieldError[];
}

export interface Session extends Named {
  principal: string;
  role?: string;
  /** Every role of a principal who holds several, `role` first. */
  roles?: string[];
  vae: string;
  access: string;
  catalogue_version: string;
}

export interface NavClass {
  class: string;
  label: string;
  description?: string;
  namespace?: string;
  read: boolean;
  create: boolean;
}

export interface Card {
  object_id: string;
  class: string;
  label: string;
  title?: string;
  state?: string;
  fields: Field[];
  data: Values;
  related?: Record<string, Related>;
}

/** A port of an object that a person uses in place of a decision on a pending change. */
export interface Instead {
  object_id: string;
  port: string;
  label: string;
  title?: string;
  /** Whether the principal can call the port on the object now. */
  available: boolean;
  /** The number of parameters of the port; one with parameters is filled in on its page. */
  params: number;
}

export interface Approval {
  pending_change_id: string;
  state: string;
  initiator?: string;
  requested_at?: string;
  expires_at?: string;
  subjects: {
    port?: string;
    port_label?: string;
    object_id?: string;
    card?: Card;
    /**
     * The ports that refuse and take back the approval of this subject (DEC-135): where
     * it is given, the item offers them — and never the rejection and the withdrawal of
     * the pending change, which would leave the object of the port as it is.
     */
    instead?: { reject?: Instead; withdraw?: Instead };
  }[];
  /** The principal is an approver the change names and may pass it on. */
  reassignable?: boolean;
}

/** The people a pending change can be passed on to, or a parameter of a port can name. */
export interface Candidates {
  pending_change_id?: string;
  items: { principal: string; name?: string }[];
}

export interface Task {
  task_id: string;
  title?: string;
  task_type?: string;
  state: string;
  owner?: string;
  due_at?: string;
  overdue?: boolean;
  source?: string;
  version_hash?: string;
}

export interface Inbox extends Named {
  principal: string;
  tasks: Task[];
  approvals: Approval[];
  requested: Approval[];
  counts: { tasks: number; approvals: number; requested: number; overdue: number };
}

export interface HistoryItem {
  at: string;
  by?: string;
  op: string;
  commit_id: string;
  state?: { from: string | null; to: string | null };
  changes?: { field: string; label: string; path: string; type: string; widget: string; old?: Json; new?: Json }[];
  approvals?: { approver: string; decision: string; at: string }[];
  message?: string;
  reason?: string;
  valid?: { from: string; to: string | null };
}

export interface History extends Named {
  object_id: string;
  class: string;
  label: string;
  title?: string;
  state?: string;
  items: HistoryItem[];
  segments?: { valid?: { from: string; to: string | null }; state?: string; version_hash?: string }[];
}

export interface Executed extends Named {
  result?: Json;
  pending?: { pending_change_id: string } | null;
}
