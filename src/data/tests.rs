use super::*;
use crate::{app, schema_sdl};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use serde_json::Value;
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use tower::ServiceExt;

const ROOT: &str = "/api/accounts/acct-7/statements/2026-11";
const ENTRY: &str = "/api/accounts/acct-7/statements/2026-11/entries/0";
const GRAPH: &str = "/api/graphql";
const READ: &str = r#"
query Ledger($account: String!) {
  statement(account: $account, month: "2026-11") {
    key { kt pk loc { kt lk } }
    account { key { kt pk } label }
    status currency
    entries {
      key { kt pk loc { kt lk } }
      postedOn amountMinor category currency revision
      merchant { key { kt pk } name }
    }
  }
}"#;
const EDIT: &str = r#"
mutation Edit($revision: Int!, $category: String!) {
  recategorize(account: "acct-7", month: "2026-11", number: 0,
    category: $category, expectedRevision: $revision) { category revision amountMinor }
}"#;

fn data() -> Vec<Item> {
    loads(include_str!("../../fixtures/ledger.json")).unwrap()
}

#[test]
fn restricted_connection_and_routes() {
    for url in [
        "postgresql://user@127.0.0.1/production",
        "postgresql://user@example.invalid/fjell_demo",
        "postgresql://127.0.0.1/fjell_demo?hostaddr=192.0.2.1",
        "host=127.0.0.1 dbname=fjell_demo options=unsafe",
        "bad",
    ] {
        assert!(DemoDb::config(url).is_err());
    }
    assert!(DemoDb::config("postgresql://user@127.0.0.1:55432/fjell_demo").is_ok());
    assert_eq!(statement_key("acct-8", "2026-11"), Err(Problem::NotFound));
    for month in ["2026-1", "2026-13", "../../foo", "2026-11/"] {
        assert_eq!(statement_key(ACCOUNT, month), Err(Problem::Invalid));
    }
    let key = statement_key(ACCOUNT, "2026-11")
        .unwrap()
        .child("entry", 0)
        .unwrap();
    assert_eq!(entry_route().unwrap().path(&key).unwrap(), &ENTRY[4..]);
    assert_eq!(entry_route().unwrap().parse(&ENTRY[4..]).unwrap(), key);
}

#[test]
fn graph_maintains_scope_and_redacts_private_fields() {
    let key = statement_key(ACCOUNT, "2026-11").unwrap();
    let mut rows = data();
    let view = project(&key, rows.clone()).unwrap();
    let projected = json!(view);
    let guided: Value = serde_json::from_str(include_str!("../../web/src/fixture.json")).unwrap();
    assert_eq!(projected, guided);
    assert_eq!(view.entries.len(), 7);
    assert_eq!(view.entries.last().unwrap().key.pk, 0);
    assert_eq!(
        view.entries.iter().map(|e| e.amount_minor).sum::<i32>(),
        -32475
    );
    for private in [
        "acct-8",
        "privateNote",
        "Never send",
        "events",
        "refs",
        "Private second account",
    ] {
        assert!(!projected.to_string().contains(private));
    }
    let mut deleted = rows[0].data()["events"].clone();
    deleted["deleted"]["at"] = json!("2026-11-29T00:00:00.000Z");
    let merchant = rows
        .iter()
        .position(|i| i.key() == &Key::new("merchant", "m-9").unwrap())
        .unwrap();
    rows[merchant] = rows[merchant]
        .with_field("events", deleted.clone())
        .unwrap();
    let without = project(&key, rows.clone()).unwrap();
    assert!(without.entries.last().unwrap().merchant.is_none());
    rows[2] = rows[2].with_field("events", deleted.clone()).unwrap();
    assert_eq!(project(&key, rows.clone()).unwrap().entries.len(), 6);
    rows[0] = rows[0].with_field("events", deleted).unwrap();
    assert_eq!(project(&key, rows), Err(Problem::NotFound));
}
#[test]
fn corrupt_or_misplaced_values_fail_closed() {
    let key = statement_key(ACCOUNT, "2026-11").unwrap();
    for (field, value) in [
        ("amountMinor", json!("100")),
        ("currency", json!("GBP")),
        ("revision", json!(0)),
        ("postedOn", json!("2026-02-30")),
        ("category", json!("secret")),
        (
            "refs",
            json!({"merchant":{"key":{"kt":"account","pk":"acct-7"}}}),
        ),
    ] {
        let mut items = data();
        items[2] = items[2].with_field(field, value).unwrap();
        assert!(project(&key, items).is_err());
    }
    for (index, field, value) in [
        (0, "label", json!("  ")),
        (0, "label", json!("🌊".repeat(128))),
        (1, "status", json!("bad-state")),
        (1, "currency", json!("EUR")),
    ] {
        let mut rows = data();
        rows[index] = rows[index].with_field(field, value).unwrap();
        assert_eq!(project(&key, rows), Err(Problem::Storage));
    }
    let mut rows = data();
    for index in 10..60 {
        let mut body = rows[2].data().clone();
        body["key"]["pk"] = json!(index);
        rows.push(Item::new(body).unwrap());
    }
    assert_eq!(project(&key, rows), Err(Problem::TooLarge));
}

fn request(method: &str, url: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(url)
        .header("host", "127.0.0.1:4317")
        .header("x-fjell-demo", "ledger")
        .header("content-type", "application/json")
        .body(if body.is_null() {
            Body::empty()
        } else {
            Body::from(body.to_string())
        })
        .unwrap()
}
async fn call(router: &Router, method: &str, url: &str, body: Value, expected: u16) -> Value {
    let response = router
        .clone()
        .oneshot(request(method, url, body))
        .await
        .unwrap();
    assert_eq!(response.status(), expected);
    assert_eq!(response.headers()["cache-control"], "private, no-store");
    assert!(
        response
            .headers()
            .get("access-control-allow-origin")
            .is_none()
    );
    serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap()).unwrap()
}
fn read(account: &str) -> Value {
    json!({"query":READ,"variables":{"account":account}})
}
fn edit(revision: i32, category: &str) -> Value {
    json!({"query":EDIT,"variables":{"revision":revision,"category":category}})
}
fn change(revision: i32, category: &str) -> Value {
    json!({"category":category,"expectedRevision":revision})
}

async fn security(router: &Router) {
    for (name, value) in [
        ("host", "untrusted.example"),
        ("sec-fetch-site", "cross-site"),
        ("x-fjell-demo", "wrong"),
    ] {
        let mut r = request("GET", ROOT, Value::Null);
        r.headers_mut().insert(name, value.parse().unwrap());
        assert_eq!(router.clone().oneshot(r).await.unwrap().status(), 403);
    }
    for bad in [
        "/api/accounts/acct-8/statements/2026-11",
        "/api/accounts/acct-7/statements/2025-03",
        "/api/accounts/acct-7/statements/2026-11/entries/99",
    ] {
        assert_eq!(
            call(router, "GET", bad, Value::Null, 404).await["code"],
            "NOT_FOUND"
        );
    }
    let denied = call(router, "POST", GRAPH, read("acct-8"), 200).await;
    assert_eq!(denied["errors"][0]["extensions"]["code"], "NOT_FOUND");
    for q in [
        "{secretMemo}",
        r#"{ statement(account:"acct-7",month:"2026-11"){entries{privateNote}} }"#,
        r#"{ a:statement(account:"acct-7",month:"2026-11"){status} b:statement(account:"acct-7",month:"2026-11"){status} c:statement(account:"acct-7",month:"2026-11"){status} }"#,
    ] {
        let result = call(router, "POST", GRAPH, json!({"query":q}), 200).await;
        assert_eq!(result["errors"][0]["message"], "Invalid GraphQL operation.");
        assert!(result["data"].is_null());
    }
    for url in [
        ENTRY.replace("/0", "/00"),
        ENTRY.replace("/0", "/-1"),
        ENTRY.replace("/0", "/not-a-number"),
    ] {
        call(router, "GET", &url, Value::Null, 400).await;
    }
    for body in [
        json!({"category":"other","amountMinor":1,"expectedRevision":1}),
        json!({"category":"other"}),
        change(0, "other"),
        change(1, "unknown"),
        json!({"category":"other","expectedRevision":true}),
    ] {
        call(router, "PATCH", ENTRY, body, 400).await;
    }
    call(
        router,
        "PATCH",
        &ENTRY.replace("acct-7", "acct-8"),
        change(1, "other"),
        404,
    )
    .await;
    call(
        router,
        "POST",
        GRAPH,
        json!({"query":"x".repeat(20_000)}),
        400,
    )
    .await;
}

#[tokio::test]
#[ignore = "requires FJELL_TEST_DATABASE_URL pointing to an isolated loopback fjell_demo database"]
async fn postgres_rest_graphql_races_and_restart() {
    let url = std::env::var("FJELL_TEST_DATABASE_URL").expect("explicit test DSN");
    let name = format!(
        "test_{}_{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let ledger = Ledger::prepare(&url, name.clone()).await.unwrap();
    let router = app(ledger.clone(), PathBuf::from("web/dist"));
    security(&router).await;
    let rest = call(&router, "GET", ROOT, Value::Null, 200).await;
    let graph = call(&router, "POST", GRAPH, read(ACCOUNT), 200).await;
    assert_eq!(rest, graph["data"]["statement"]);
    let value = call(&router, "GET", ENTRY, Value::Null, 200).await;
    assert_eq!(value["amountMinor"], -1250);
    assert_eq!(value["key"]["pk"], 0);
    assert_eq!(value["revision"], 1);
    let changed = call(&router, "PATCH", ENTRY, change(1, "travel"), 200).await;
    assert_eq!(changed["revision"], 2);
    assert_eq!(changed["amountMinor"], -1250);
    let stale = call(&router, "POST", GRAPH, edit(1, "meals"), 200).await;
    assert_eq!(stale["errors"][0]["extensions"]["code"], "CONFLICT");
    let saved = call(&router, "POST", GRAPH, edit(2, "maps"), 200).await;
    assert_eq!(saved["data"]["recategorize"]["revision"], 3);
    assert_eq!(
        call(&router, "GET", ENTRY, Value::Null, 200).await["category"],
        "maps"
    );
    call(&router, "PATCH", ENTRY, change(2, "other"), 409).await;
    let (a, b) = tokio::join!(
        ledger.recategorize(ACCOUNT, "2026-11", 0, "meals".into(), 3),
        ledger.recategorize(ACCOUNT, "2026-11", 0, "travel".into(), 3)
    );
    let winner = match (a, b) {
        (Ok(row), Err(Problem::Conflict)) | (Err(Problem::Conflict), Ok(row)) => row,
        other => panic!("expected one conditional winner {other:?}"),
    };
    assert_eq!(winner.revision, 4);
    let reopened = Ledger::prepare(&url, name.clone()).await.unwrap();
    let snapshot = reopened.statement(ACCOUNT, "2026-11").await.unwrap();
    assert_eq!(snapshot.entries.last(), Some(&winner));
    assert_eq!(snapshot.entries.len(), 7);
    let blocked = reopened
        .store
        .slots
        .clone()
        .acquire_many_owned(8)
        .await
        .unwrap();
    assert_eq!(
        reopened.statement(ACCOUNT, "2026-11").await,
        Err(Problem::Busy)
    );
    drop(blocked);
    let rollback: Result<(), Problem> = reopened
        .store
        .run(|tx| {
            let key = statement_key(ACCOUNT, "2026-11")?.child("entry", 0)?;
            let mut store = PostgresStore(tx);
            let row = active(&mut store, &key)?;
            assert_eq!(
                row.data()["privateNote"],
                "Never send this memo to a client"
            );
            store.remove(&row)?;
            Err(Problem::Storage)
        })
        .await;
    assert_eq!(rollback, Err(Problem::Storage));
    assert_eq!(
        reopened.statement(ACCOUNT, "2026-11").await.unwrap(),
        snapshot
    );
    // Force a failure *after* a write, during projection of a different entry.
    // The next read must recover the pre-mutation revision and category.
    let broken = reopened
        .store
        .run(|tx| {
            let key = statement_key(ACCOUNT, "2026-11")?.child("entry", 1)?;
            let mut store = PostgresStore(tx);
            let original = active(&mut store, &key)?;
            let bad = original.with_field("currency", json!("EUR"))?;
            store.replace(&original, &bad)?;
            Ok((original, bad))
        })
        .await
        .unwrap();
    assert_eq!(
        reopened
            .recategorize(ACCOUNT, "2026-11", 0, "other".into(), 4)
            .await,
        Err(Problem::Storage)
    );
    reopened
        .store
        .run(move |tx| {
            PostgresStore(tx).replace(&broken.1, &broken.0)?;
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(
        reopened.statement(ACCOUNT, "2026-11").await.unwrap(),
        snapshot
    );
    // A closed statement stays readable but neither transport may write.
    reopened
        .store
        .run(|tx| {
            let key = statement_key(ACCOUNT, "2026-11")?;
            let mut store = PostgresStore(tx);
            let original = active(&mut store, &key)?;
            store.replace(&original, &original.with_field("status", json!("closed"))?)?;
            Ok(())
        })
        .await
        .unwrap();
    call(&router, "PATCH", ENTRY, change(4, "other"), 409).await;
    let closed = call(&router, "POST", GRAPH, edit(4, "other"), 200).await;
    assert_eq!(closed["errors"][0]["extensions"]["code"], "CONFLICT");
    let closed = reopened.statement(ACCOUNT, "2026-11").await.unwrap();
    assert_eq!(closed.status, "closed");
    assert_eq!(closed.entries, snapshot.entries);
    let db = reopened.store.db.clone();
    tokio::task::spawn_blocking(move || {
        // The schema name is generated locally by this test and has no request input.
        assert!(
            name.starts_with("test_")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_digit() || b"test_".contains(&b))
        );
        db.connect(NoTls)
            .unwrap()
            .batch_execute(&format!("DROP SCHEMA {name} CASCADE"))
            .unwrap();
    })
    .await
    .unwrap();
}

#[test]
fn graphql_schema_is_an_explicit_contract() {
    let sdl = schema_sdl();
    assert_eq!(sdl, include_str!("../../docs/schema.graphql"));
    assert!(sdl.contains("recategorize("));
    assert!(sdl.contains("expectedRevision: Int!"));
    assert!(!sdl.contains("privateNote"));
}

#[test]
fn monotonic_utc_milliseconds_even_when_the_clock_is_behind() {
    let value = event_time(&json!("9998-12-31T23:59:59.999Z")).unwrap();
    assert_eq!(value, "9999-01-01T00:00:00.000Z");
    assert_eq!(event_time(&json!(null)), Err(Problem::Storage));
    assert_eq!(
        event_time(&json!("9999-12-31T23:59:59.999Z")),
        Err(Problem::Storage)
    );
}
