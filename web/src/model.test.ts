import { afterEach, expect, it, vi } from "vitest";
import fixture from "./fixture.json";
import { parseStatement, parseEntry, money, dateLabel } from "./model";
import { read, save, trace } from "./api";

const statement = parseStatement(fixture);
const entry = statement.entries.find((e) => e.key.pk === 0)!;
const wire = fixture.entries.find((e) => e.key.pk === 0)!;
afterEach(() => {
  vi.unstubAllGlobals();
});

it("one full nested identity and one independent merchant survive the projection", () => {
  expect(entry.key.loc.map((loc) => loc.lk)).toEqual(["2026-11", "acct-7"]);
  expect(entry.merchant?.key.pk).toBe("m-9");
  expect(money(entry.amountMinor)).toBe("-$12.50");
  expect(dateLabel(entry.postedOn)).toBe("Nov 2");
  expect(statement.entries.reduce((n, e) => n + e.amountMinor, 0)).toBe(-32475);
  expect(parseEntry({ ...wire, merchant: null }).merchant).toBeNull();
  expect(parseStatement({ ...fixture, entries: [] }).entries).toHaveLength(0);
});
it("rejects bad types, extra fields and incomplete owners", () => {
  for (const obj of [
    null,
    { ...wire, privateNote: "secret" },
    { ...wire, revision: 0 },
    { ...wire, amountMinor: 0.1 },
    { ...wire, category: "untrusted" },
    { ...wire, postedOn: "2026-11-31" },
    { ...wire, key: { ...wire.key, pk: "0" } },
    { ...wire, key: { ...wire.key, pk: false } },
    { ...wire, key: { ...wire.key, loc: wire.key.loc.toReversed() } },
    {
      ...wire,
      key: {
        ...wire.key,
        loc: [wire.key.loc[0], { kt: "account", lk: "acct-8" }],
      },
    },
    {
      ...wire,
      merchant: { name: "Invalid", key: { kt: "account", pk: "acct-8" } },
    },
  ])
    expect(() => parseEntry(obj)).toThrow();
  for (const obj of [
    { ...fixture, entries: [wire, wire] },
    { ...fixture, status: "invalid" },
    { ...fixture, account: { ...fixture.account, label: "  " } },
    { ...fixture, account: { ...fixture.account, label: "🌊".repeat(128) } },
    { ...fixture, entries: Array(51).fill(wire) },
    {
      ...fixture,
      account: { ...fixture.account, key: { kt: "account", pk: "acct-8" } },
    },
    { ...fixture, key: { ...fixture.key, pk: "2025-12" } },
  ])
    expect(() => parseStatement(obj)).toThrow();
});

it("submits a category and revision, preserving private server fields", () => {
  const rest = trace("REST", { row: entry, category: "travel" });
  expect(rest.path).toBe("/api/accounts/acct-7/statements/2026-11/entries/0");
  expect(rest.body).toEqual({ category: "travel", expectedRevision: 1 });
  const graph = trace("GraphQL", { row: entry, category: "travel" });
  expect(graph.body?.variables).toEqual({
    account: "acct-7",
    month: "2026-11",
    number: 0,
    expectedRevision: 1,
    category: "travel",
  });
});

for (const protocol of ["REST", "GraphQL"] as const) {
  it(protocol + " unpacks a read and a confirmed mutation", async () => {
    const next = { ...wire, category: "travel", revision: 2 };
    const fetcher = vi
      .fn()
      .mockResolvedValueOnce(
        Response.json(
          protocol === "REST" ? fixture : { data: { statement: fixture } },
        ),
      )
      .mockResolvedValueOnce(
        Response.json(
          protocol === "REST" ? next : { data: { recategorize: next } },
        ),
      );
    vi.stubGlobal("fetch", fetcher);
    expect((await read(protocol)).value).toEqual(statement);
    expect((await save(protocol, entry, "travel")).value).toEqual(next);
    expect(fetcher.mock.calls[0]?.[1].cache).toBe("no-store");
  });
  it(
    protocol + " reports stale edits and never retries an uncertain write",
    async () => {
      const fetcher = vi
        .fn()
        .mockResolvedValueOnce(
          protocol === "REST"
            ? Response.json({}, { status: 409 })
            : Response.json({ errors: [{ extensions: { code: "CONFLICT" } }] }),
        )
        .mockRejectedValueOnce(new Error("network"));
      vi.stubGlobal("fetch", fetcher);
      await expect(save(protocol, entry, "maps")).rejects.toMatchObject({
        code: "CONFLICT",
      });
      await expect(save(protocol, entry, "other")).rejects.toThrow();
      expect(fetcher).toHaveBeenCalledTimes(2);
    },
  );
}
it("rejects mismatched mutation identities, invalid reads and partial GraphQL failures", async () => {
  const fetcher = vi
    .fn()
    .mockResolvedValueOnce(
      Response.json({
        ...wire,
        key: { ...wire.key, pk: 1 },
        revision: 2,
        category: "maps",
      }),
    )
    .mockResolvedValueOnce(
      Response.json({
        data: { statement: fixture },
        errors: [{ message: "secret" }],
      }),
    )
    .mockResolvedValueOnce(new Response("private", { status: 500 }));
  vi.stubGlobal("fetch", fetcher);
  await expect(save("REST", entry, "maps")).rejects.toMatchObject({
    code: "INVALID",
  });
  await expect(read("GraphQL")).rejects.toMatchObject({ code: "UNAVAILABLE" });
  await expect(read("REST")).rejects.toMatchObject({ code: "UNAVAILABLE" });
});
