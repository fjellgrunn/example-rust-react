use super::*;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use fjell_lib::MemoryStore;
use std::time::{SystemTime, UNIX_EPOCH};
use tower::ServiceExt;

fn fixture() -> (MemoryStore, Item) {
    let rows = fixture::items().unwrap();
    fjell_validation::validate_snapshot(&rows).unwrap();
    let mut store = MemoryStore::from_items(&rows).unwrap();
    let owner = active(&mut store, &season_key(TENANT).unwrap()).unwrap();
    (store, owner)
}

fn replace(store: &mut MemoryStore, key: &Key, field: &str, value: Value) {
    let original = active(store, key).unwrap();
    let replacement = original.with_field(field, value).unwrap();
    store.replace(&original, &replacement).unwrap();
}

#[test]
fn a_typed_registration_is_distinct_from_the_independent_player() {
    let (mut store, owner) = fixture();
    let view = project(&mut store, TENANT, &owner).unwrap();
    assert_eq!(view.count, 2);
    assert_eq!(
        json!(view.players[0]),
        json!({
            "registration": {
                "kt":"registration","pk":0,
                "loc":[{"kt":"season","lk":"2026"},{"kt":"team","lk":"harbor"},{"kt":"tenant","lk":"north"}]
            },
            "player":{"kt":"player","pk":"0"},
            "name":"Mina Dahl"
        })
    );
    assert_eq!(view.players[1].player.pk, "2");
    let second = owner.key().child("registration", 2).unwrap();
    replace(
        &mut store,
        &second,
        "events",
        json!({
            "created":{"at":"2026-11-01T00:00:00.000Z"},
            "updated":{"at":"2026-11-01T00:00:00.000Z"},
            "deleted":{"at":"2026-11-02T00:00:00.000Z"}
        }),
    );
    let remaining = project(&mut store, TENANT, &owner).unwrap();
    assert_eq!(remaining.players, &view.players[..1]);
    assert_eq!(remaining.count, 1);
    assert_eq!(project(&mut store, "south", &owner), Err(Problem::NotFound));
    let stale = owner.with_field("revision", json!(0)).unwrap();
    assert_eq!(project(&mut store, TENANT, &stale), Err(Problem::Storage));
}

#[test]
fn reject_invalid_joins_and_missing_or_ambiguous_decisions() {
    let (mut store, owner) = fixture();
    let first = owner.key().child("registration", 0).unwrap();
    for invalid in [
        json!({}),
        json!({"player":{"key":{"kt":"team","pk":"0"}}}),
        json!({"player":{"key":{"kt":"player","pk":"1"}}}),
        json!({"player":{"key":{"kt":"player","pk":0}}}),
        json!({"player":{"key":{"kt":"player","pk":" "}}}),
        json!({"player":{"key":{"kt":"player","pk":"x".repeat(65)}}}),
        json!({"player":{"key":{"kt":"player","pk":"0","loc":[{"kt":"tenant","lk":"north"}]}}}),
        json!({"player":{"key":{"kt":"player","pk":"away-0"}}}),
    ] {
        let (mut bad, _) = fixture();
        replace(&mut bad, &first, "refs", invalid);
        assert_eq!(project(&mut bad, TENANT, &owner), Err(Problem::Storage));
    }
    let player = Key::new("player", "0").unwrap();
    for name in [json!(1), json!(" "), json!("x".repeat(81))] {
        let (mut bad, _) = fixture();
        replace(&mut bad, &player, "name", name);
        assert_eq!(project(&mut bad, TENANT, &owner), Err(Problem::Storage));
    }
    let clearance = first.child("clearance", 0).unwrap();
    replace(&mut store, &clearance, "approved", json!("yes"));
    assert_eq!(project(&mut store, TENANT, &owner), Err(Problem::Storage));
    let row = active(&mut store, &clearance).unwrap();
    store.remove(&row).unwrap();
    assert_eq!(project(&mut store, TENANT, &owner), Err(Problem::NotFound));
}

#[test]
fn reject_string_registration_zero_and_oversize_scopes() {
    let (mut store, owner) = fixture();
    let first = active(&mut store, &owner.key().child("registration", 0).unwrap()).unwrap();
    let mut body = first.data().clone();
    body["key"]["pk"] = json!(-1);
    let negative = Item::new(body.clone()).unwrap();
    store.create(&negative).unwrap();
    assert_eq!(project(&mut store, TENANT, &owner), Err(Problem::Storage));
    store.remove(&negative).unwrap();
    body["key"]["pk"] = json!("0");
    store.create(&Item::new(body.clone()).unwrap()).unwrap();
    assert_eq!(project(&mut store, TENANT, &owner), Err(Problem::Storage));
    for number in 5..51 {
        body["key"]["pk"] = json!(number);
        store.create(&Item::new(body.clone()).unwrap()).unwrap();
    }
    assert_eq!(project(&mut store, TENANT, &owner), Err(Problem::TooLarge));
}

const PATH: &str = "/api/tenants/north/teams/harbor/seasons/2026/roster";
const GRAPH: &str = "/api/graphql";
const READ: &str = r#"query Read($tenant:String!) {
    roster(tenant:$tenant,team:"harbor",season:"2026") {
        view tenant team season revision count
        players { registration {kt pk loc {kt lk}} player {kt pk} name }
    }
}"#;
const SUBMIT: &str = r#"mutation Submit($lineup:Lineup!) {
    submit(tenant:"north",team:"harbor",season:"2026",lineup:$lineup) {
        accepted revision
    }
}"#;

async fn call(router: &Router, path: &str, body: Value, expected: u16) -> Value {
    let request = Request::builder()
        .method(if body.is_null() { "GET" } else { "POST" })
        .uri(path)
        .header("host", "127.0.0.1:4317")
        .header("x-fjell-demo", "roster")
        .header("content-type", "application/json")
        .body(if body.is_null() {
            Body::empty()
        } else {
            Body::from(body.to_string())
        })
        .unwrap();
    let reply = router.clone().oneshot(request).await.unwrap();
    assert_eq!(reply.status(), expected);
    assert_eq!(reply.headers()["cache-control"], "private, no-store");
    let result = to_bytes(reply.into_body(), 16384).await.unwrap();
    let raw = std::str::from_utf8(&result).unwrap();
    for word in [
        "privateNote",
        "restricted",
        "clearance",
        "suspension",
        "Sam Lee",
        "Noa Hill",
    ] {
        assert!(!raw.contains(word));
    }
    serde_json::from_slice(&result).unwrap()
}

fn read(tenant: &str) -> Value {
    json!({"query":READ,"variables":{"tenant":tenant}})
}

fn submit_request(rev: i32, players: Value) -> Value {
    json!({"query":SUBMIT,"variables":{"lineup":{"expectedRevision":rev,"players":players}}})
}

#[tokio::test]
#[ignore = "requires an isolated loopback fjell_demo database"]
async fn two_coaches_one_owner_race_and_revocation() {
    let url = std::env::var("FJELL_TEST_DATABASE_URL").expect("explicit test DSN");
    let schema = format!(
        "test_{}_{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let db = DemoDb::prepare(&url, schema.clone(), fixture::items)
        .await
        .unwrap();
    let authority = Roster {
        store: db.clone(),
        tenant: TENANT,
    };
    let router = authority.clone().app("web/dist-roster".into());
    let away = Roster {
        store: db.clone(),
        tenant: "south",
    }
    .app("web/dist-roster".into());
    let schema_request = Request::get("/schema.graphql")
        .header("host", "localhost")
        .body(Body::empty())
        .unwrap();
    let sdl = router.clone().oneshot(schema_request).await.unwrap();
    assert_eq!(sdl.status(), 200);
    let body = to_bytes(sdl.into_body(), 16384).await.unwrap();
    let schema_text = std::str::from_utf8(&body).unwrap();
    assert!(schema_text.contains("submit("));
    assert!(!schema_text.contains("clearance"));
    let first = call(&router, PATH, Value::Null, 200).await;
    assert_eq!(
        call(&router, GRAPH, read(TENANT), 200).await["data"]["roster"],
        first
    );
    for wrong in [
        PATH.replace("north", "south"),
        PATH.replace("harbor", "summit"),
        PATH.replace("2026", "2025"),
    ] {
        assert_eq!(
            call(&router, &wrong, Value::Null, 404).await,
            json!({"code":"NOT_FOUND"})
        );
    }
    assert_eq!(
        call(&away, PATH, Value::Null, 404).await,
        json!({"code":"NOT_FOUND"})
    );
    let other = call(&away, GRAPH, read("south"), 200).await;
    assert_eq!(
        other["data"]["roster"]["players"][0]["player"]["pk"],
        "away-0"
    );
    assert_eq!(
        call(&router, GRAPH, read("south"), 200).await["errors"][0]["extensions"]["code"],
        "NOT_FOUND"
    );
    for invalid in [
        json!({"expectedRevision":1,"players":[0,"2"]}),
        json!({"expectedRevision":1,"players":["0","2"],"clearance":true}),
        json!({"expectedRevision":1,"players":[]}),
        json!({"expectedRevision":1,"players":vec!["x";51]}),
        json!({"expectedRevision":0,"players":["0","2"]}),
    ] {
        call(&router, PATH, invalid, 400).await;
    }
    call(&router, GRAPH, json!({"query":"x".repeat(20_000)}), 400).await;
    let blocked = call(
        &router,
        GRAPH,
        json!({"query":r#"{roster(tenant:"north",team:"harbor",season:"2026"){clearance}}"#}),
        200,
    )
    .await;
    assert_eq!(
        blocked["errors"][0]["message"],
        "Invalid GraphQL operation."
    );
    let (a, b) = tokio::join!(
        authority.decide(1, Decision::Correct),
        authority.decide(1, Decision::Correct)
    );
    assert!(matches!(
        (a, b),
        (Ok(2), Err(Problem::Conflict)) | (Err(Problem::Conflict), Ok(2))
    ));
    let next = call(&router, PATH, Value::Null, 200).await;
    assert_eq!(next["count"], first["count"]);
    assert_eq!(next["players"][0]["player"]["pk"], "1");
    for invalid in [
        submit_request(1, json!(["0", "2"])),
        submit_request(2, json!(["0", "2"])),
        submit_request(2, json!(["1", "1"])),
    ] {
        assert_eq!(
            call(&router, GRAPH, invalid, 200).await["errors"][0]["extensions"]["code"],
            "CONFLICT"
        );
    }
    let receipt = json!({"accepted":true,"revision":2});
    let lineup = json!({"expectedRevision":2,"players":["1","2"]});
    assert_eq!(call(&router, PATH, lineup.clone(), 200).await, receipt);
    assert_eq!(
        call(&router, GRAPH, submit_request(2, json!(["1", "2"])), 200).await["data"]["submit"],
        receipt
    );
    let reopened = DemoDb::prepare(&url, schema, fixture::items).await.unwrap();
    reopened
        .run(|tx| {
            let owner = active(&mut PostgresStore(tx), &season_key(TENANT)?)?;
            assert_eq!(
                owner.data()["lastSubmission"],
                json!({"revision":2,"players":["1","2"]})
            );
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(
        authority.decide(2, Decision::Restore).await,
        Err(Problem::Conflict)
    );
    assert_eq!(
        authority.decide(1, Decision::Correct).await,
        Err(Problem::Conflict)
    );
    assert_eq!(authority.decide(2, Decision::Revoke).await, Ok(3));
    assert_eq!(
        authority.decide(3, Decision::Revoke).await,
        Err(Problem::Conflict)
    );
    call(&router, PATH, lineup, 404).await;
    call(&router, PATH, Value::Null, 404).await;
    assert_eq!(
        call(&router, GRAPH, read(TENANT), 200).await["errors"][0]["extensions"]["code"],
        "NOT_FOUND"
    );
    assert_eq!(
        authority.decide(3, Decision::Correct).await,
        Err(Problem::Conflict)
    );
    assert_eq!(authority.decide(3, Decision::Restore).await, Ok(4));
    assert_eq!(call(&router, PATH, Value::Null, 200).await["revision"], 4);
    assert_eq!(call(&away, GRAPH, read("south"), 200).await, other);
    // Damage the independent reference after restore, then verify both decisions and revision roll back.
    db.run(|tx| {
        let mut store = PostgresStore(tx);
        let player = active(&mut store, &Key::new("player", "2")?)?;
        store.replace(&player, &player.with_field("name", json!(""))?)?;
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        authority.decide(4, Decision::Correct).await,
        Err(Problem::Storage)
    );
    db.run(|tx| {
        let mut store = PostgresStore(tx);
        let owner = active(&mut store, &season_key(TENANT)?)?;
        let row = active(
            &mut store,
            &owner
                .key()
                .child("registration", 0)?
                .child("suspension", 0)?,
        )?;
        assert_eq!(revision(&owner)?, 4);
        assert!(flag(&row, "inEffect")?);
        Ok(())
    })
    .await
    .unwrap();
    db.drop_test_schema().await;
}

#[tokio::test]
async fn roster_requires_a_loopback_demo_database() {
    for coach in [Coach::North, Coach::South] {
        assert!(matches!(
            Roster::open("postgresql://user@127.0.0.1/production", coach).await,
            Err(Problem::Invalid)
        ));
    }
}

#[test]
fn graphql_lineup_preserves_text_identifiers() {
    use async_graphql::{InputType, value};
    let Ok(valid) = Lineup::parse(Some(value!({"expectedRevision":1,"players":["0","2"]}))) else {
        panic!("text player keys must parse")
    };
    assert_eq!(valid.players, ["0", "2"]);
    assert!(Lineup::parse(Some(value!({"expectedRevision":1,"players":[0,"2"]}))).is_err());
}
