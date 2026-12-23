//! Convert the trusted graph selection to the same narrow shape on both transports.
use crate::data::{ACCOUNT, Problem};
use async_graphql::SimpleObject;
use fjell_graph_api::Graph;
use fjell_types::{Id, Item, Key};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(SimpleObject, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Location {
    kt: String,
    lk: String,
}
#[derive(SimpleObject, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PrimaryKey {
    pub kt: String,
    pub pk: String,
}
#[derive(SimpleObject, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StatementKey {
    kt: String,
    pk: String,
    loc: Vec<Location>,
}
#[derive(SimpleObject, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EntryKey {
    kt: String,
    pub pk: i32,
    loc: Vec<Location>,
}
#[derive(SimpleObject, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Merchant {
    pub key: PrimaryKey,
    pub name: String,
}
#[derive(SimpleObject, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub key: PrimaryKey,
    pub label: String,
}
/// A projection cannot be deserialized as a complete Fjell Item.
#[derive(SimpleObject, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entry {
    pub key: EntryKey,
    pub amount_minor: i32,
    pub currency: String,
    pub category: String,
    pub posted_on: String,
    pub revision: i32,
    pub merchant: Option<Merchant>,
}
#[derive(SimpleObject, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Statement {
    key: StatementKey,
    pub account: Account,
    pub status: String,
    pub currency: String,
    pub entries: Vec<Entry>,
}

fn visible(row: &Item) -> bool {
    row.data()["events"]["deleted"]["at"].is_null()
}

// JavaScript counts UTF-16 code units. Apply the same limit as the React reader.
fn display_text(value: &str) -> bool {
    !value.trim().is_empty() && value.encode_utf16().count() < 256
}

pub fn project(statement: &Key, items: Vec<Item>) -> Result<Statement, Problem> {
    // Keep the selection on the server. The caller cannot request internal fields
    // by adding GraphQL aliases, fragments or arbitrary JSON properties.
    let schema = serde_json::from_str(include_str!("../fixtures/schema.json"))?;
    let mut query: Value = serde_json::from_str(include_str!("../fixtures/selection.json"))?;
    query["root"] = json!(statement);
    let active: HashSet<_> = items
        .iter()
        .filter(|r| visible(r))
        .map(|r| r.key().clone())
        .collect();
    let root = Id::from(ACCOUNT);
    let graph = Graph::new(&schema, items)?;
    let view = graph.query(&query, |key| {
        active.contains(key)
            && (key.kt() == "merchant" || key.loc().last().map_or(key.pk(), |p| &p.lk) == &root)
    })?;
    if view.is_null() {
        return Err(Problem::NotFound);
    }
    let account = &view["edges"]["account"]["nodes"][0];
    if account.is_null() {
        return Err(Problem::NotFound);
    }
    let list = &view["edges"]["entries"];
    if !list["nextOffset"].is_null() {
        return Err(Problem::TooLarge);
    }
    let Id::Text(month) = statement.pk() else {
        return Err(Problem::Storage);
    };
    let mut entries = Vec::new();
    for node in list["nodes"].as_array().ok_or(Problem::Storage)? {
        let mut entry = node["fields"].clone();
        entry["key"] = node["key"].clone();
        let merchant = &node["edges"]["merchant"]["nodes"][0];
        entry["merchant"] = if merchant.is_null() {
            Value::Null
        } else {
            json!({"key":merchant["key"],"name":merchant["fields"]["name"]})
        };
        let row: Entry = serde_json::from_value(entry)?;
        if row.key.pk < 0
            || row.revision < 1
            || row.merchant.as_ref().is_some_and(|m| {
                !display_text(&m.name) || !display_text(&m.key.pk) || m.key.kt != "merchant"
            })
            || row.currency != "USD"
            || !crate::data::CATEGORIES.contains(&row.category.as_str())
            || row.posted_on.len() != 10
            || !row.posted_on.starts_with(month)
            || time::Date::parse(
                &row.posted_on,
                time::macros::format_description!("[year]-[month]-[day]"),
            )
            .is_err()
        {
            return Err(Problem::Storage);
        }
        entries.push(row);
    }
    entries.sort_by(|a, b| b.posted_on.cmp(&a.posted_on).then(b.key.pk.cmp(&a.key.pk)));
    let mut fields = view["fields"].clone();
    fields["key"] = view["key"].clone();
    fields["account"] = json!({"key":account["key"],"label":account["fields"]["label"]});
    fields["entries"] = json!(entries);
    let result: Statement = serde_json::from_value(fields)?;
    if result.currency != "USD"
        || !matches!(result.status.as_str(), "closed" | "open")
        || !display_text(&result.account.label)
        || result.account.key.pk != ACCOUNT
    {
        return Err(Problem::Storage);
    }
    Ok(result)
}
