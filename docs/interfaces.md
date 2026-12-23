# One projection, two public APIs

Start the local service as described in [the README](../README.md).
All example requests target the synthetic ledger. Run the reads in any order.

## REST

Read an individual purchase with numeric ID zero.

```sh
curl -fsS -H 'X-Fjell-Demo: ledger' \
  http://127.0.0.1:4317/api/accounts/acct-7/statements/2026-11/entries/0
```

The same path without `/entries/0` returns the statement. A fragment of the entry follows.

```json
{
  "key": {
    "kt": "entry",
    "pk": 0,
    "loc": [
      { "kt": "statement", "lk": "2026-11" },
      { "kt": "account", "lk": "acct-7" }
    ]
  },
  "amountMinor": -1250,
  "currency": "USD",
  "category": "books",
  "revision": 1,
  "merchant": { "key": { "kt": "merchant", "pk": "m-9" }, "name": "North Pier Books" }
}
```

Use the revision returned by GET. On a fresh fixture the value is 1.

```sh
curl -isS -X PATCH -H 'X-Fjell-Demo: ledger' -H 'Content-Type: application/json' \
  --data '{"category":"travel","expectedRevision":1}' \
  http://127.0.0.1:4317/api/accounts/acct-7/statements/2026-11/entries/0
```

The first change returns revision 2. Repeating the same PATCH returns HTTP 409.
A wrong owner and a missing entry both yield 404. Noncanonical entry numbers such
as `00` and attempts to submit an amount return 400.

## GraphQL

Use the same path through the data model. Request only the fields your screen needs.

```sh
curl -fsS -H 'X-Fjell-Demo: ledger' -H 'Content-Type: application/json' \
  --data '{"query":"query($a:String!,$m:String!){statement(account:$a,month:$m){account{label} entries{key{pk loc{kt lk}} category revision merchant{name}}}}","variables":{"a":"acct-7","m":"2026-11"}}' \
  http://127.0.0.1:4317/api/graphql
```

Restore the original category after the successful PATCH on a fresh database.

```sh
curl -fsS -H 'X-Fjell-Demo: ledger' -H 'Content-Type: application/json' \
  --data '{"query":"mutation($a:String!,$m:String!,$r:Int!,$c:String!){recategorize(account:$a,month:$m,number:0,expectedRevision:$r,category:$c){key{pk} category revision}}","variables":{"a":"acct-7","m":"2026-11","r":2,"c":"books"}}' \
  http://127.0.0.1:4317/api/graphql
```

Inspect `errors` even with a 200 response. A stale revision reports
`errors[0].extensions.code` equal to `CONFLICT`. Use a fresh read before retrying.
Read the [schema](schema.graphql), fetch `/schema.graphql` or print it offline
with `cargo run --locked -- --schema`. Mutation input is limited to an entry
identity, category and expected revision. The complete stored document stays on the server.

## Storage and graph boundaries

The SQL adapter stores each full Item in `fjell_ledger.fjell_items`. The token names
the complete key. The owner column is the immediate parent's complete token.
The body preserves portable JSON. A membership index orders children by type, owner
and token. Here is a read-only inspection for the disposable Compose project.

```sh
docker compose exec -T db psql -U fjell -d fjell_demo -c \
 "SELECT kt, owner, token FROM fjell_ledger.fjell_items WHERE kt='entry' ORDER BY owner, token"
```

A November statement uses four scoped reads for its account, statement, direct entries
and the small public merchant directory. The server-owned [graph schema](../fixtures/schema.json)
and [selection](../fixtures/selection.json) map these records to a limited view.
The graph checks the policy at each key, including a separate decision for a merchant.
A private memo stays on the full Item. The REST view and GraphQL response use integer
minor units so two decimal places survive a round trip. For a normalized PostgreSQL
design with foreign keys, compare the [SQL bridge](https://getfjell.com/bridge.html).
