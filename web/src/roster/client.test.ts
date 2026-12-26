import { afterEach, expect, test, vi } from "vitest";
import { parse, read, registrationPath, submit } from "./client";

const first = {
  registration: {
    kt: "registration",
    pk: 0,
    loc: [
      { kt: "season", lk: "2026" },
      { kt: "team", lk: "harbor" },
      { kt: "tenant", lk: "north" },
    ],
  },
  player: { kt: "player", pk: "0" },
  name: "Mina Dahl",
};
const second = {
  registration: { ...first.registration, pk: 2 },
  player: { kt: "player", pk: "2" },
  name: "Theo Voss",
};
const raw = {
  view: "eligible-roster/1",
  tenant: "north",
  team: "harbor",
  season: "2026",
  count: 2,
  revision: 1,
  players: [first, second],
};
const view = parse(raw);
afterEach(() => {
  vi.unstubAllGlobals();
});
function reply(data: unknown, status = 200) {
  const fetch = vi.fn().mockResolvedValue(Response.json(data, { status }));
  vi.stubGlobal("fetch", fetch);
  return fetch;
}

test("keeps the complete registration, player type and numeric zero", () => {
  expect(registrationPath).toBe("registration • season • team • tenant");
  expect(view).toEqual({ revision: 1, count: 2, players: [first, second] });
  expect(parse({ ...raw, count: 0, players: [] })).toEqual({
    revision: 1,
    count: 0,
    players: [],
  });
});

test("rejects invalid owner, private properties, wrong types and ambiguous identities", () => {
  for (const change of [
    { tenant: "south" },
    { team: "other" },
    { season: 2026 },
    { view: "eligible-roster/2" },
    { count: true },
    { count: 51 },
    { revision: 0 },
    { revision: 2147483648 },
    { players: [first] },
    { players: null },
    { players: [second, first] },
    { players: [first, { ...second, player: first.player }] },
    { clearance: "no" },
  ])
    expect(() => parse({ ...raw, ...change })).toThrow();
  for (const change of [
    { name: " " },
    { name: "a".repeat(81) },
    { player: { kt: "player", pk: 0 } },
    { player: { kt: "other", pk: "0" } },
    { privateNote: "omit" },
    { registration: { ...first.registration, pk: "0" } },
    { registration: { ...first.registration, kt: "other" } },
    { registration: { ...first.registration, loc: [] } },
    {
      registration: {
        ...first.registration,
        loc: [...first.registration.loc].reverse(),
      },
    },
    {
      registration: {
        ...first.registration,
        loc: [{ kt: "season", lk: "2024" }, ...first.registration.loc.slice(1)],
      },
    },
  ])
    expect(() =>
      parse({ ...raw, players: [{ ...first, ...change }, second] }),
    ).toThrow();
});

test("REST and GraphQL only submit the reviewed revision and player IDs", async () => {
  const get = reply(raw);
  await expect(read("REST", 0)).resolves.toEqual(view);
  expect(get.mock.calls[0]?.[1].method).toBe("GET");
  reply({ data: { roster: raw } });
  await expect(read("GraphQL", 1, view)).resolves.toEqual(view);
  const lineup = { expectedRevision: 1, players: ["0", "2"] };
  const receipt = { accepted: true, revision: 1 };
  const rest = reply(receipt);
  await submit("REST", view);
  expect(JSON.parse(rest.mock.calls[0]?.[1].body)).toEqual(lineup);
  const graph = reply({ data: { submit: receipt } });
  await submit("GraphQL", view);
  expect(JSON.parse(graph.mock.calls[0]?.[1].body).variables).toEqual({
    tenant: "north",
    team: "harbor",
    season: "2026",
    lineup,
  });
});

test("never replaces a higher revision or an incompatible answer", async () => {
  reply(raw);
  await expect(read("REST", 2)).rejects.toThrow();
  reply(raw);
  await expect(read("REST", 1, { ...view, revision: 2 })).rejects.toThrow();
  reply({ ...raw, players: [{ ...first, name: "Other" }, second] });
  await expect(read("REST", 1, view)).rejects.toMatchObject({
    code: "CONFLICT",
  });
  reply({ ...raw, revision: 2 });
  await expect(read("REST", 1, view)).resolves.toMatchObject({ revision: 2 });
});

test("denials, malformed errors and failed receipts cannot signal success", async () => {
  for (const [status, code] of [
    [403, "DENIED"],
    [404, "DENIED"],
    [409, "CONFLICT"],
    [500, "UNKNOWN"],
  ] as const) {
    reply({}, status);
    await expect(read("REST", 1)).rejects.toMatchObject({ code });
  }
  for (const [error, code] of [
    [{ extensions: { code: "NOT_FOUND" } }, "DENIED"],
    [{ extensions: { code: "CONFLICT" } }, "CONFLICT"],
    [{ extensions: { code: "BUSY" } }, "UNKNOWN"],
    [{ message: "bad" }, "UNKNOWN"],
  ] as const) {
    reply({ errors: [error] });
    await expect(submit("GraphQL", view)).rejects.toMatchObject({ code });
  }
  for (const data of [null, { data: {} }, { errors: "oops" }, { errors: [] }]) {
    reply(data);
    await expect(read("GraphQL", 1)).rejects.toThrow();
  }
  for (const receipt of [
    { accepted: false, revision: 1 },
    { accepted: true, revision: 2 },
  ]) {
    const send = reply(receipt);
    await expect(submit("REST", view)).rejects.toThrow();
    expect(send).toHaveBeenCalledTimes(1);
  }
});
