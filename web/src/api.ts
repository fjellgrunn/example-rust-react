import {
  account,
  month,
  parseEntry,
  parseStatement,
  record,
  ensure,
  type Statement,
  type Entry,
  type Category,
} from "./model";
export const guided = import.meta.env.MODE === "guide";
export type Protocol = "REST" | "GraphQL";
export type Trace = {
  method: "GET" | "POST" | "PATCH";
  path: string;
  body?: Record<string, unknown>;
};
export type Reply<T> = { request: Trace; response: unknown; value: T };
export class LedgerError extends Error {
  constructor(public readonly code: "CONFLICT" | "UNAVAILABLE" | "INVALID") {
    super(code);
  }
}
const path = `/api/accounts/${account}/statements/${month}`;
const fields = `key { kt pk loc { kt lk } }
      amountMinor currency category postedOn revision
      merchant { key { kt pk } name }`;
const query = `query Ledger($account: String!, $month: String!) {
  statement(account: $account, month: $month) {
    key { kt pk loc { kt lk } }
    account { key { kt pk } label }
    status currency
    entries {
      ${fields}
    }
  }
}`;
const mutation = `mutation Recategorize(
  $account: String!, $month: String!, $number: Int!,
  $category: String!, $expectedRevision: Int!
) {
  recategorize(
    account: $account, month: $month, number: $number,
    category: $category, expectedRevision: $expectedRevision
  ) {
      ${fields}
  }
}`;

export function trace(
  protocol: Protocol,
  edit?: { row: Entry; category: Category },
): Trace {
  const change = edit
    ? { category: edit.category, expectedRevision: edit.row.revision }
    : undefined;
  if (protocol === "REST") {
    if (edit)
      return {
        method: "PATCH",
        path: `${path}/entries/${edit.row.key.pk}`,
        body: change,
      };
    return { method: "GET", path };
  }
  return {
    method: "POST",
    path: "/api/graphql",
    body: {
      query: edit ? mutation : query,
      variables: {
        account,
        month,
        ...(edit ? { number: edit.row.key.pk, ...change } : {}),
      },
    },
  };
}

async function send(req: Trace, signal?: AbortSignal): Promise<unknown> {
  const timeout = AbortSignal.timeout(10_000);
  const response = await fetch(req.path, {
    method: req.method,
    headers: {
      "X-Fjell-Demo": "ledger",
      ...(req.body ? { "Content-Type": "application/json" } : {}),
    },
    body: req.body ? JSON.stringify(req.body) : undefined,
    credentials: "same-origin",
    cache: "no-store",
    redirect: "error",
    signal: signal ? AbortSignal.any([signal, timeout]) : timeout,
  });
  if (response.status === 409) throw new LedgerError("CONFLICT");
  if (!response.ok) throw new LedgerError("UNAVAILABLE");
  const result: unknown = await response.json();
  if (
    record(result) &&
    Array.isArray(result.errors) &&
    result.errors.length > 0
  ) {
    const error: unknown = result.errors[0];
    const stale =
      record(error) &&
      record(error.extensions) &&
      error.extensions.code === "CONFLICT";
    throw new LedgerError(stale ? "CONFLICT" : "UNAVAILABLE");
  }
  return result;
}

function unpack(
  response: unknown,
  protocol: Protocol,
  field: "statement" | "recategorize",
): unknown {
  if (protocol === "REST") return response;
  ensure(
    record(response) &&
      record(response.data) &&
      Object.hasOwn(response.data, field),
  );
  return response.data[field];
}

// The guide build never sends data to an API. Vite removes this branch in the live build.
let local: Statement | undefined;
async function sample() {
  if (!local) local = parseStatement((await import("./fixture.json")).default);
  return local;
}
function envelope(value: unknown, protocol: Protocol, name: string) {
  return protocol === "REST" ? value : { data: { [name]: value } };
}

export async function read(
  protocol: Protocol,
  signal?: AbortSignal,
): Promise<Reply<Statement>> {
  const request = trace(protocol);
  const response = guided
    ? envelope(await sample(), protocol, "statement")
    : await send(request, signal);
  const value = parseStatement(unpack(response, protocol, "statement"));
  return { request, value, response: envelope(value, protocol, "statement") };
}

export async function save(
  protocol: Protocol,
  row: Entry,
  category: Category,
): Promise<Reply<Entry>> {
  const request = trace(protocol, { row, category });
  let response: unknown;
  if (guided) {
    const source = await sample();
    const stored = source.entries.find((i) => i.key.pk === row.key.pk);
    if (!stored || stored.revision !== row.revision)
      throw new LedgerError("CONFLICT");
    const next = { ...stored, category, revision: stored.revision + 1 };
    local = {
      ...source,
      entries: source.entries.map((item) => (item === stored ? next : item)),
    };
    response = envelope(next, protocol, "recategorize");
  } else {
    response = await send(request);
  }
  const value = parseEntry(unpack(response, protocol, "recategorize"));
  if (
    value.key.pk !== row.key.pk ||
    value.revision !== row.revision + 1 ||
    value.category !== category ||
    value.amountMinor !== row.amountMinor ||
    value.postedOn !== row.postedOn ||
    value.merchant?.key.pk !== row.merchant?.key.pk
  )
    throw new LedgerError("INVALID");
  return {
    request,
    value,
    response: envelope(value, protocol, "recategorize"),
  };
}
