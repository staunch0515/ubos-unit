// The calls of the client: sign-in (the identity API of the Server), the UI route group
// and the decisions on pending changes and tasks. A session is the bearer token of a
// sign-in, kept for the browser tab (sessionStorage); the Server takes the identity of
// every request from it.

import type {
  Candidates, Executed, FieldError, History, Inbox, ListPayload, NavClass, PortForm, Session, Values, ViewPayload,
} from "./types";

/** A refusal of the Server: an RFC 9457 problem with the registered code. */
export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string,
    /** The errors of a form, per field (`field: null`: of the whole form). */
    readonly errors: FieldError[] = [],
    /** The session is over: the client signs in again. */
    readonly ended = false,
  ) {
    super(message);
  }
}

interface Problem {
  code?: string;
  detail?: string;
  explanation?: unknown;
  errors?: FieldError[];
}

/** Whether a refusal says the session is over (`IAM.DENIED` with the reason of the identity service). */
function ended(status: number, p: Problem): boolean {
  const reason = (p.explanation as { reason?: unknown } | null)?.reason;
  return status === 401 || (p.code === "IAM.DENIED" && typeof reason === "string"
    && /^(bearer_required|invalid_token|session_|idle_|expired)/.test(reason));
}

/** The words of a refusal: what the Server says, else what its code means. */
function wording(status: number, p: Problem): string {
  const said =
    typeof p.explanation === "string"
      ? p.explanation
      : typeof (p.explanation as { message?: unknown } | null)?.message === "string"
        ? (p.explanation as { message: string }).message
        : p.detail;
  if (ended(status, p)) return "The sign-in is not valid any more.";
  if (said && said !== p.code) return said;
  if (status === 403) return "You are not permitted to do this.";
  if (status === 404) return "Not found, or you are not permitted to see it.";
  if (status === 409) return "This is no longer possible: the object has changed.";
  return p.code ?? `The Server answered ${status}.`;
}

const KEY = "ubos.session";

interface Stored {
  token: string;
  tenant: string;
  vae: string;
  principal: string;
}

export class Api {
  private constructor(private readonly s: Stored) {}

  get vae(): string {
    return this.s.vae;
  }

  get principal(): string {
    return this.s.principal;
  }

  /** The session of this tab, if it holds one. */
  static restore(): Api | null {
    try {
      const raw = sessionStorage.getItem(KEY);
      return raw ? new Api(JSON.parse(raw) as Stored) : null;
    } catch {
      return null;
    }
  }

  /** Sign in with a username and a password (and the code of an authenticator, if enrolled). */
  static async signIn(username: string, password: string, totp?: string, tenant?: string): Promise<Api> {
    const headers: Record<string, string> = { "content-type": "application/json" };
    if (tenant) headers["ubtp-tenant"] = tenant;
    const body: Values = { username, password };
    if (totp) body.totp = totp;
    const r = await fetch("/api/v1/identity/sign-in", { method: "POST", headers, body: JSON.stringify(body) });
    const answer = (await r.json().catch(() => ({}))) as Problem & { token?: string; principal?: string };
    if (!r.ok || !answer.token || !answer.principal) {
      throw new ApiError(r.status, answer.code ?? "", r.status === 429
        ? "Too many attempts. Try again later."
        : "The username or the password is not right.");
    }
    // where the principal works: the VAEs of its tenant, the default one first; the
    // address may name another (?vae=…)
    const where = await fetch("/api/v1/ui", { headers: { authorization: `Bearer ${answer.token}` } });
    const place = (await where.json().catch(() => ({}))) as { tenant?: string; vaes?: string[] };
    const vaes = place.vaes ?? [];
    const wanted = new URLSearchParams(window.location.search).get("vae");
    const vae = wanted && vaes.includes(wanted) ? wanted : vaes[0];
    if (!where.ok || !vae) throw new ApiError(where.status, "", "This account has no workspace on this Server.");
    const stored: Stored = { token: answer.token, tenant: place.tenant ?? "", vae, principal: answer.principal };
    sessionStorage.setItem(KEY, JSON.stringify(stored));
    return new Api(stored);
  }

  async signOut(): Promise<void> {
    sessionStorage.removeItem(KEY);
    await fetch("/api/v1/identity/sign-out", { method: "POST", headers: this.headers() }).catch(() => undefined);
  }

  private headers(): Record<string, string> {
    return { "content-type": "application/json", authorization: `Bearer ${this.s.token}` };
  }

  private async call<T>(method: string, path: string, body?: unknown): Promise<T> {
    const r = await fetch(path, {
      method,
      headers: this.headers(),
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const answer = (await r.json().catch(() => null)) as unknown;
    if (!r.ok) {
      const p = (answer ?? {}) as Problem;
      const over = ended(r.status, p);
      if (over) sessionStorage.removeItem(KEY);
      throw new ApiError(r.status, p.code ?? "", wording(r.status, p), p.errors ?? [], over);
    }
    return answer as T;
  }

  private ui<T>(method: string, path: string, body?: unknown): Promise<T> {
    return this.call<T>(method, `/api/v1/ui/${encodeURIComponent(this.s.vae)}/${path}`, body);
  }

  session(): Promise<Session> {
    return this.ui("GET", "session");
  }

  async navigation(): Promise<NavClass[]> {
    return (await this.ui<{ classes: NavClass[] }>("GET", "navigation")).classes;
  }

  list(cls: string, cursor?: string): Promise<ListPayload> {
    return this.ui("POST", "view", { class: cls, mode: "list", cursor });
  }

  /** The view of an object in a mode of the standard (STD-CLS-023): shown, or edited. */
  view(object: string, mode: "view" | "edit" = "view", staged?: Values): Promise<ViewPayload> {
    return this.ui("POST", "view", { object, mode, staged });
  }

  newForm(cls: string, staged?: Values): Promise<ViewPayload> {
    return this.ui("POST", "view", { class: cls, mode: "create", staged });
  }

  save(target: { object: string } | { class: string }, staged: Values): Promise<{ object_id: string }> {
    return this.ui("POST", "save", { ...target, staged });
  }

  port(object: string, port: string, params?: Values): Promise<PortForm> {
    return this.ui("POST", "port", { object, port, params });
  }

  execute(object: string, port: string, params: Values): Promise<Executed> {
    return this.ui("POST", "execute", { object, port, params });
  }

  inbox(): Promise<Inbox> {
    return this.ui("GET", "inbox");
  }

  history(object: string): Promise<History> {
    return this.ui("GET", `history?object=${encodeURIComponent(object)}`);
  }

  /** The people a pending change can be passed on to. */
  candidates(id: string): Promise<Candidates> {
    return this.ui("GET", `candidates?pending_change=${encodeURIComponent(id)}`);
  }

  /** The people a parameter of a port that picks a person can name. */
  people(object: string, port: string, parameter: string): Promise<Candidates> {
    const q = new URLSearchParams({ object, port, parameter });
    return this.ui("GET", `candidates?${q.toString()}`);
  }

  /** A decision on a pending change (IF-DVM-028 through the Server). */
  decide(id: string, action: "approve" | "reject" | "withdraw" | "reassign", body: Values = {}): Promise<unknown> {
    const vae = encodeURIComponent(this.s.vae);
    return this.call("POST", `/api/v1/pending/${vae}/changes/${encodeURIComponent(id)}/${action}`, body);
  }

  /** A transition of a task (FR-FLOW-053). */
  task(action: "claim" | "release" | "reassign", body: Values): Promise<unknown> {
    return this.call("POST", `/api/v1/work/${encodeURIComponent(this.s.vae)}/tasks/${action}`, body);
  }
}
