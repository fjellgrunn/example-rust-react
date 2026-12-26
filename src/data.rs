//! Local-only PostgreSQL transaction boundary. No caller-controlled SQL identifiers.
use crate::projection::{Entry, Statement, project};
use fjell_core::{Collection, Reader, Store};
use fjell_http_api::{IdType, Route, Segment};
use fjell_lib::Library;
use fjell_lib_sql::PostgresStore;
use fjell_types::{Error, Item, Key, loads};
use postgres::{Config, NoTls, Transaction, config::Host, error::SqlState};
use serde_json::json;
use std::{sync::Arc, time::Duration};
use tokio::sync::Semaphore;

/// This synthetic principal is fixed by the server, independent of the request.
pub const ACCOUNT: &str = "acct-7";
pub const CATEGORIES: [&str; 6] = ["books", "maps", "travel", "meals", "lodging", "other"];

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Problem {
    Invalid,
    NotFound,
    Conflict,
    TooLarge,
    Storage,
    Busy,
}

fn sql_problem(e: &postgres::Error) -> Problem {
    if matches!(
        e.code(),
        Some(&SqlState::T_R_SERIALIZATION_FAILURE | &SqlState::T_R_DEADLOCK_DETECTED)
    ) {
        Problem::Conflict
    } else {
        Problem::Storage
    }
}
impl From<postgres::Error> for Problem {
    fn from(error: postgres::Error) -> Self {
        sql_problem(&error)
    }
}
impl From<Error> for Problem {
    fn from(error: Error) -> Self {
        match error {
            Error::Conflict | Error::Duplicate => Self::Conflict,
            Error::Backend(_, source) => source
                .downcast_ref::<postgres::Error>()
                .map_or(Self::Storage, sql_problem),
            _ => Self::Storage,
        }
    }
}
impl From<serde_json::Error> for Problem {
    fn from(_: serde_json::Error) -> Self {
        Self::Storage
    }
}

pub fn entry_route() -> Result<Route, Problem> {
    Ok(Route::new(vec![
        Segment::new("accounts", "account", IdType::Text)?,
        Segment::new("statements", "statement", IdType::Text)?,
        Segment::new("entries", "entry", IdType::Number)?,
    ])?)
}
pub fn statement_key(account: &str, month: &str) -> Result<Key, Problem> {
    if account != ACCOUNT {
        return Err(Problem::NotFound);
    }
    if month.len() != 7
        || !month.as_bytes()[0].is_ascii_digit()
        || time::Date::parse(
            &format!("{month}-01"),
            time::macros::format_description!("[year]-[month]-[day]"),
        )
        .is_err()
        || month.starts_with("0000")
    {
        return Err(Problem::Invalid);
    }
    Ok(Key::new("account", account)?.child("statement", month)?)
}

#[derive(Clone)]
pub(crate) struct DemoDb {
    db: Config,
    schema: String,
    slots: Arc<Semaphore>,
}
impl DemoDb {
    fn config(url: &str) -> Result<Config, Problem> {
        let mut db = url.parse::<Config>().map_err(|_| Problem::Invalid)?;
        if !matches!(db.get_hosts(),[Host::Tcp(host)] if host=="127.0.0.1")
            || !db.get_hostaddrs().is_empty()
            || db.get_dbname() != Some("fjell_demo")
            || db.get_options().is_some()
        {
            return Err(Problem::Invalid);
        }
        db.connect_timeout(Duration::from_secs(4));
        Ok(db)
    }

    // Only fixed schema names and locally generated test names belong here.
    pub(crate) async fn prepare(
        url: &str,
        schema: String,
        fixture: fn() -> Result<Vec<Item>, Problem>,
    ) -> Result<Self, Problem> {
        let database = Self {
            db: Self::config(url)?,
            schema,
            slots: Arc::new(Semaphore::new(8)),
        };
        let init = database.clone();
        tokio::task::spawn_blocking(move || -> Result<(), Problem> {
            let mut client = init.db.connect(NoTls)?;
            let mut tx = client.transaction()?;
            tx.batch_execute("SET LOCAL statement_timeout = '5s'; SET LOCAL lock_timeout = '3s'")?;
            tx.query_one("SELECT pg_advisory_xact_lock(51422023)", &[])?;
            tx.batch_execute(&format!(
                "CREATE SCHEMA IF NOT EXISTS {}; SET LOCAL search_path = {}, pg_catalog",
                init.schema, init.schema
            ))?;
            tx.batch_execute(
                "CREATE TABLE IF NOT EXISTS fixture_version(version integer PRIMARY KEY)",
            )?;
            let fresh = tx.execute(
                "INSERT INTO fixture_version VALUES(1) ON CONFLICT DO NOTHING",
                &[],
            )? == 1;
            let mut store = PostgresStore(&mut tx);
            store.initialize()?;
            if fresh {
                let items = fixture()?;
                fjell_validation::validate_snapshot(&items)?;
                for row in items {
                    store.create(&row)?;
                }
            }
            tx.commit()?;
            Ok(())
        })
        .await
        .map_err(|_| Problem::Storage)??;
        Ok(database)
    }

    #[cfg(test)]
    pub(crate) async fn drop_test_schema(&self) {
        let db = self.db.clone();
        let name = self.schema.clone();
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

    pub(crate) async fn run<T, F>(&self, operation: F) -> Result<T, Problem>
    where
        T: Send + 'static,
        F: FnOnce(&mut Transaction<'_>) -> Result<T, Problem> + Send + 'static,
    {
        // Keep synchronous postgres clients, their transactions and drops off Tokio worker threads.
        let permit = self
            .slots
            .clone()
            .try_acquire_owned()
            .map_err(|_| Problem::Busy)?;
        let db = self.db.clone();
        let schema = self.schema.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let mut client = db.connect(NoTls)?;
            let mut tx = client
                .build_transaction()
                .isolation_level(postgres::IsolationLevel::RepeatableRead)
                .start()?;
            tx.batch_execute(&format!(
                "SET LOCAL search_path = {schema}, pg_catalog; \
                 SET LOCAL statement_timeout = '5s'; SET LOCAL lock_timeout = '3s'"
            ))?;
            let result = operation(&mut tx)?;
            tx.commit()?;
            Ok(result)
        })
        .await
        .map_err(|_| Problem::Storage)?
    }
}

#[derive(Clone)]
pub struct Ledger {
    store: DemoDb,
}

impl Ledger {
    pub async fn open(url: &str) -> Result<Self, Problem> {
        Self::prepare(url, "fjell_ledger".into()).await
    }

    async fn prepare(url: &str, schema: String) -> Result<Self, Problem> {
        let store = DemoDb::prepare(url, schema, || {
            Ok(loads(include_str!("../fixtures/ledger.json"))?)
        })
        .await?;
        Ok(Self { store })
    }

    pub async fn statement(&self, account: &str, month: &str) -> Result<Statement, Problem> {
        let key = statement_key(account, month)?;
        self.store.run(move |tx| read_statement(tx, &key)).await
    }

    pub async fn recategorize(
        &self,
        account: &str,
        month: &str,
        number: i32,
        category: String,
        expected_revision: i32,
    ) -> Result<Entry, Problem> {
        let statement = statement_key(account, month)?;
        if !CATEGORIES.contains(&category.as_str()) || number < 0 || expected_revision < 1 {
            return Err(Problem::Invalid);
        }
        let key = statement.child("entry", i64::from(number))?;
        self.store
            .run(move |tx| {
                let mut store = PostgresStore(tx);
                let owner = statement.parent().ok_or(Problem::Storage)?;
                active(&mut store, &owner)?;
                if active(&mut store, &statement)?.data()["status"] != "open" {
                    return Err(Problem::Conflict);
                }
                let old = active(&mut store, &key)?;
                if old.data()["revision"] != expected_revision {
                    return Err(Problem::Conflict);
                }
                let revision = expected_revision.checked_add(1).ok_or(Problem::Conflict)?;
                let mut events = old.data()["events"].clone();
                events["updated"]["at"] = json!(event_time(&events["updated"]["at"])?);
                let next = old
                    .with_field("category", json!(category))?
                    .with_field("revision", json!(revision))?
                    .with_field("events", events)?;
                let policy = |before: Option<&Item>, after: Option<&Item>| match (before, after) {
                    (Some(a), Some(b)) => {
                        a.key() == &key
                            && b.key() == &key
                            && a.data()["amountMinor"] == b.data()["amountMinor"]
                            && a.data()["currency"] == b.data()["currency"]
                            && a.data()["refs"] == b.data()["refs"]
                    }
                    _ => false,
                };
                Library::new(store, policy).replace(&old, &next)?;
                // A failed projection rolls back the whole mutation.
                let snapshot = read_statement(tx, &statement)?;
                snapshot
                    .entries
                    .into_iter()
                    .find(|entry| entry.key.pk == number)
                    .ok_or(Problem::Storage)
            })
            .await
    }
}
pub(crate) fn active(store: &mut impl Reader, key: &Key) -> Result<Item, Problem> {
    store
        .get(key)?
        .filter(|r| r.data()["events"]["deleted"]["at"].is_null())
        .ok_or(Problem::NotFound)
}
fn read_statement(tx: &mut Transaction<'_>, key: &Key) -> Result<Statement, Problem> {
    let mut store = PostgresStore(tx);
    let owner = key.parent().ok_or(Problem::Storage)?;
    let mut rows = vec![active(&mut store, &owner)?, active(&mut store, key)?];
    // Two indexed collections serve all entries and the small public merchant directory.
    // Check the extra row so a larger fixture can never be silently truncated.
    let entries = store.children("entry", Some(key), 51, 0)?;
    let directory = store.children("merchant", None, 51, 0)?;
    if entries.len() > 50 || directory.len() > 50 {
        return Err(Problem::TooLarge);
    }
    rows.extend(entries);
    rows.extend(directory);
    project(key, rows)
}

// The fixture has synthetic dates. Preserve monotonic event times on machines
// whose clock precedes those dates, including repeated edits within one millisecond.
pub(crate) fn event_time(previous: &serde_json::Value) -> Result<String, Problem> {
    let profile = time::macros::format_description!(
        "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z"
    );
    let previous =
        time::PrimitiveDateTime::parse(previous.as_str().ok_or(Problem::Storage)?, profile)
            .map_err(|_| Problem::Storage)?;
    let earliest = previous
        .assume_utc()
        .checked_add(time::Duration::MILLISECOND)
        .ok_or(Problem::Storage)?;
    time::OffsetDateTime::now_utc()
        .max(earliest)
        .format(profile)
        .map_err(|_| Problem::Storage)
}

#[cfg(test)]
mod tests;
