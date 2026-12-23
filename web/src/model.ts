import type { ComKey, Coordinate, PriKey } from "@fjell/types";
import { validateComKey } from "@fjell/validation";

export const account = "acct-7";
export const month = "2026-11";
export const categories = [
  "books",
  "maps",
  "travel",
  "meals",
  "lodging",
  "other",
] as const;
export type Category = (typeof categories)[number];

export type EntryKey = ComKey<"entry", "statement", "account"> & { pk: number };
export interface Merchant {
  key: PriKey<"merchant">;
  name: string;
}
export interface Entry {
  key: EntryKey;
  category: Category;
  revision: number;
  amountMinor: number;
  postedOn: string;
  currency: "USD";
  merchant: Merchant | null;
}
export interface Statement {
  key: ComKey<"statement", "account">;
  account: { key: PriKey<"account">; label: string };
  entries: Entry[];
  status: "open" | "closed";
  currency: "USD";
}

const coordinate: Coordinate<"entry", "statement", "account"> = {
  kta: ["entry", "statement", "account"],
  scopes: [],
  toString: () => "entry • statement • account",
};
export function ensure(value: unknown): asserts value {
  if (!value) throw new Error("Invalid ledger response");
}
export function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function fields(
  value: unknown,
  names: string[],
): asserts value is Record<string, unknown> {
  ensure(
    record(value) &&
      Object.keys(value).length === names.length &&
      names.every((k) => Object.hasOwn(value, k)),
  );
}
function string(value: unknown): string {
  ensure(
    typeof value === "string" && value.trim().length > 0 && value.length < 256,
  );
  return value;
}
function number(value: unknown, min: number): number {
  ensure(
    typeof value === "number" &&
      Number.isSafeInteger(value) &&
      value >= min &&
      value <= 2147483647,
  );
  return value;
}
function location<T extends string>(obj: unknown, kt: T, lk: string) {
  fields(obj, ["kt", "lk"]);
  ensure(obj.kt === kt && obj.lk === lk);
  return { kt, lk };
}
export function isCategory(value: unknown): value is Category {
  return categories.some((key) => key === value);
}
function merchant(value: unknown): Merchant | null {
  if (value === null) return null;
  fields(value, ["key", "name"]);
  fields(value.key, ["kt", "pk"]);
  ensure(value.key.kt === "merchant");
  return {
    key: { kt: "merchant", pk: string(value.key.pk) },
    name: string(value.name),
  };
}

// Build a validated projection explicitly. A transport response is not a writable Item.
export function parseEntry(value: unknown): Entry {
  fields(value, [
    "key",
    "currency",
    "amountMinor",
    "category",
    "revision",
    "postedOn",
    "merchant",
  ]);
  fields(value.key, ["kt", "pk", "loc"]);
  ensure(
    value.key.kt === "entry" &&
      Array.isArray(value.key.loc) &&
      value.key.loc.length === 2,
  );
  const key: EntryKey = {
    kt: "entry",
    pk: number(value.key.pk, 0),
    loc: [
      location(value.key.loc[0], "statement", month),
      location(value.key.loc[1], "account", account),
    ],
  };
  validateComKey(key, coordinate, "ledger");
  ensure(value.currency === "USD" && isCategory(value.category));
  const date = string(value.postedOn);
  ensure(/^2026-11-(0[1-9]|[12][0-9]|30)$/.test(date));
  return {
    key,
    category: value.category,
    currency: value.currency,
    amountMinor: number(value.amountMinor, -2147483648),
    revision: number(value.revision, 1),
    postedOn: date,
    merchant: merchant(value.merchant),
  };
}
export function parseStatement(value: unknown): Statement {
  fields(value, ["key", "account", "status", "currency", "entries"]);
  fields(value.account, ["key", "label"]);
  fields(value.account.key, ["kt", "pk"]);
  fields(value.key, ["kt", "pk", "loc"]);
  ensure(
    value.account.key.kt === "account" && value.account.key.pk === account,
  );
  ensure(
    value.key.kt === "statement" &&
      value.key.pk === month &&
      Array.isArray(value.key.loc) &&
      value.key.loc.length === 1,
  );
  const key: ComKey<"statement", "account"> = {
    kt: "statement",
    pk: month,
    loc: [location(value.key.loc[0], "account", account)],
  };
  ensure(
    (value.status === "open" || value.status === "closed") &&
      value.currency === "USD",
  );
  ensure(Array.isArray(value.entries) && value.entries.length <= 50);
  const entries = value.entries.map(parseEntry);
  ensure(new Set(entries.map((row) => row.key.pk)).size === entries.length);
  return {
    key,
    account: {
      key: { kt: "account", pk: account },
      label: string(value.account.label),
    },
    status: value.status,
    currency: value.currency,
    entries,
  };
}
export function money(minor: number) {
  return new Intl.NumberFormat("en-US", {
    style: "currency",
    currency: "USD",
  }).format(minor / 100);
}
export function dateLabel(iso: string) {
  return new Intl.DateTimeFormat("en-US", {
    month: "short",
    day: "numeric",
    timeZone: "UTC",
  }).format(new Date(iso));
}
