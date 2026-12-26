import type { ComKey, Coordinate, PriKey } from "@fjell/types";
import { validateComKey } from "@fjell/validation";
import { record } from "../model";

export type Protocol = "REST" | "GraphQL";
export type Member = {
  registration: ComKey<"registration", "season", "team", "tenant"> & {
    pk: number;
  };
  player: PriKey<"player"> & { pk: string };
  name: string;
};
export type View = {
  revision: number;
  count: number;
  players: Member[];
};
const scope = { tenant: "north", team: "harbor", season: "2026" } as const;
const coordinate: Coordinate<"registration", "season", "team", "tenant"> = {
  kta: ["registration", "season", "team", "tenant"],
  scopes: [],
  toString: () => "registration • season • team • tenant",
};
export const registrationPath = coordinate.toString();
const query = `query Roster($tenant:String!, $team:String!, $season:String!) {
  roster(tenant:$tenant, team:$team, season:$season) {
    view tenant team season revision count
    players { registration {kt pk loc {kt lk}} player {kt pk} name }
  }
}`;
const mutation = `mutation Submit($tenant:String!, $team:String!, $season:String!, $lineup:Lineup!) {
  submit(tenant:$tenant, team:$team, season:$season, lineup:$lineup) {
    accepted revision
  }
}`;

export class Fault extends Error {
  constructor(public readonly code: "CONFLICT" | "DENIED" | "UNKNOWN") {
    super(code);
  }
}

function check(ok: unknown): asserts ok {
  if (!ok) throw new Fault("UNKNOWN");
}
function fields(
  obj: unknown,
  keys: string[],
): asserts obj is Record<string, unknown> {
  check(
    record(obj) &&
      Object.keys(obj).length === keys.length &&
      keys.every((k) => Object.hasOwn(obj, k)),
  );
}
function number(n: unknown, min: number) {
  check(
    typeof n === "number" && Number.isInteger(n) && n >= min && n <= 2147483647,
  );
  return n;
}
function text(s: unknown, bytes: number) {
  check(
    typeof s === "string" &&
      s.trim() &&
      new TextEncoder().encode(s).length <= bytes,
  );
  return s;
}
function location<T extends keyof typeof scope>(obj: unknown, kt: T) {
  fields(obj, ["kt", "lk"]);
  check(obj.kt === kt && obj.lk === scope[kt]);
  return { kt, lk: scope[kt] };
}
function member(row: unknown): Member {
  fields(row, ["registration", "player", "name"]);
  const { registration: key, player } = row;
  fields(player, ["kt", "pk"]);
  check(player.kt === "player");
  fields(key, ["kt", "pk", "loc"]);
  check(
    key.kt === "registration" && Array.isArray(key.loc) && key.loc.length === 3,
  );
  const registration: Member["registration"] = {
    kt: "registration",
    pk: number(key.pk, 0),
    loc: [
      location(key.loc[0], "season"),
      location(key.loc[1], "team"),
      location(key.loc[2], "tenant"),
    ],
  };
  validateComKey(registration, coordinate, "roster");
  return {
    registration,
    player: { kt: "player", pk: text(player.pk, 64) },
    name: text(row.name, 80),
  };
}

export function parse(input: unknown): View {
  fields(input, [
    "view",
    "tenant",
    "team",
    "season",
    "revision",
    "count",
    "players",
  ]);
  check(
    input.view === "eligible-roster/1" &&
      input.tenant === scope.tenant &&
      input.team === scope.team &&
      input.season === scope.season,
  );
  const count = number(input.count, 0);
  check(
    count <= 50 &&
      Array.isArray(input.players) &&
      input.players.length === count,
  );
  const players = input.players.map(member);
  check(new Set(players.map((p) => p.player.pk)).size === count);
  let previous = -1;
  for (const p of players) {
    check(p.registration.pk > previous);
    previous = p.registration.pk;
  }
  return { revision: number(input.revision, 1), count, players };
}

function failure(code: unknown): never {
  if (code === "NOT_FOUND") throw new Fault("DENIED");
  if (code === "CONFLICT") throw new Fault("CONFLICT");
  throw new Fault("UNKNOWN");
}

async function call(protocol: Protocol, view?: View): Promise<unknown> {
  const lineup = view && {
    expectedRevision: view.revision,
    players: view.players.map((p) => p.player.pk),
  };
  const graph = protocol === "GraphQL";
  const body = graph
    ? { query: view ? mutation : query, variables: { ...scope, lineup } }
    : lineup;
  const response = await fetch(
    graph
      ? "/api/graphql"
      : "/api/tenants/north/teams/harbor/seasons/2026/roster",
    {
      method: body ? "POST" : "GET",
      headers: {
        "X-Fjell-Demo": "roster",
        ...(body ? { "Content-Type": "application/json" } : {}),
      },
      body: body && JSON.stringify(body),
      cache: "no-store",
      redirect: "error",
      signal: AbortSignal.timeout(10_000),
    },
  );
  if (response.status === 403 || response.status === 404)
    throw new Fault("DENIED");
  if (response.status === 409) throw new Fault("CONFLICT");
  check(response.ok);
  const raw: unknown = await response.json();
  if (!graph) return raw;
  check(record(raw));
  if (raw.errors) {
    const first: unknown = Array.isArray(raw.errors) && raw.errors[0];
    failure(record(first) && record(first.extensions) && first.extensions.code);
  }
  const key = view ? "submit" : "roster";
  fields(raw.data, [key]);
  return raw.data[key];
}

export async function read(protocol: Protocol, floor: number, prior?: View) {
  const next = parse(await call(protocol));
  check(next.revision >= floor && (!prior || next.revision >= prior.revision));
  if (
    prior &&
    next.revision === prior.revision &&
    JSON.stringify(next) !== JSON.stringify(prior)
  ) {
    throw new Fault("CONFLICT");
  }
  return next;
}

export async function submit(protocol: Protocol, view: View) {
  const receipt = await call(protocol, view);
  fields(receipt, ["revision", "accepted"]);
  check(receipt.accepted === true && receipt.revision === view.revision);
}
