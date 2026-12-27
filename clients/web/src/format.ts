// How values are written for people. Nothing here knows a class or a field by name.

import type { Json } from "./types";

/** `close_period` → "Close period": the words of a name that has no label of its own. */
export function words(name: string): string {
  const t = name.replace(/[_.-]+/g, " ").replace(/([a-z])([A-Z])/g, "$1 $2").trim().toLowerCase();
  return t.charAt(0).toUpperCase() + t.slice(1);
}

const DATE = new Intl.DateTimeFormat("en-US", { year: "numeric", month: "short", day: "numeric", timeZone: "UTC" });
const INSTANT = new Intl.DateTimeFormat("en-US", {
  year: "numeric", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit", timeZone: "UTC", timeZoneName: "short",
});

export function date(value: string): string {
  const d = new Date(`${value.slice(0, 10)}T00:00:00Z`);
  return Number.isNaN(d.getTime()) ? value : DATE.format(d);
}

export function instant(value: string): string {
  const d = new Date(value);
  return Number.isNaN(d.getTime()) ? value : INSTANT.format(d);
}

/** Whether a text is an instant in the canonical form (UTC). */
export function isInstant(value: string): boolean {
  return /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z$/.test(value);
}

/** Whether a text is a date in the canonical form. */
export function isDate(value: string): boolean {
  return /^\d{4}-\d{2}-\d{2}$/.test(value) && !Number.isNaN(new Date(`${value}T00:00:00Z`).getTime());
}

export function isUuid(value: string): boolean {
  return /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i.test(value);
}

/** A short form of an identifier nobody reads in full: its end. Identifiers made one
 *  after the other begin alike (a time, a common prefix) and differ at the end. */
export function short(value: string): string {
  if (isUuid(value) || value.startsWith("did:")) return `…${value.slice(-8)}`;
  return value;
}

/** Whether a text is the address of an object. */
export function isAddress(value: string): boolean {
  return value.startsWith("ubos://");
}

/** The end of a reference: of an address its last part without the selectors, shortened
 *  like an identifier. The address itself is never shown. */
export function tail(value: string): string {
  if (!isAddress(value)) return short(value);
  const path = value.slice("ubos://".length).split(/[?#]/)[0] ?? "";
  const last = path.split("/").filter((part) => part !== "").pop() ?? "";
  if (isUuid(last)) return short(last);
  return last.length > 12 ? `…${last.slice(-8)}` : last;
}

export function plain(value: Json | undefined): string {
  if (value === null || value === undefined) return "";
  if (typeof value === "string") return value;
  if (typeof value === "number" || typeof value === "boolean") return String(value);
  return JSON.stringify(value);
}
