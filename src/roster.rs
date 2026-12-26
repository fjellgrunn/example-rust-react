//! A local, synthetic roster. Policy, eligibility and write validation stay on the authority.
use crate::{
    Problem,
    data::{DemoDb, active, event_time},
    projection::{Location, PrimaryKey},
};
use async_graphql::{InputObject, SimpleObject};
use fjell_core::{Collection, Store};
use fjell_lib_sql::PostgresStore;
use fjell_types::{Id, Item, Key};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

mod fixture;
#[cfg(test)]
mod tests;
mod transport;

const TENANT: &str = "north";
const TEAM: &str = "harbor";
const SEASON: &str = "2026";
const LIMIT: usize = 50;

/// Selected at startup, never from a request header or URL.
#[derive(Clone, Copy)]
pub enum Coach {
    North,
    South,
}

#[derive(Clone)]
pub struct Roster {
    store: DemoDb,
    // The demo host selects the coach. Scope supplied over HTTP can only narrow access.
    tenant: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, SimpleObject)]
struct Registration {
    kt: String,
    pk: i32,
    loc: Vec<Location>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, SimpleObject)]
struct Member {
    registration: Registration,
    player: PrimaryKey,
    name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, SimpleObject)]
struct View {
    view: String,
    tenant: String,
    team: String,
    season: String,
    revision: i32,
    count: i32,
    players: Vec<Member>,
}

#[derive(Deserialize, InputObject)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Lineup {
    expected_revision: i32,
    players: Vec<String>,
}

/// Accessible to a local fixture owner only. No HTTP route accepts a decision.
#[derive(Clone, Copy)]
pub enum Decision {
    Correct,
    Revoke,
    Restore,
}

fn season_key(tenant: &str) -> Result<Key, Problem> {
    Ok(Key::new("tenant", tenant)?
        .child("team", TEAM)?
        .child("season", SEASON)?)
}

fn flag(row: &Item, field: &str) -> Result<bool, Problem> {
    row.data()[field].as_bool().ok_or(Problem::Storage)
}

fn revision(row: &Item) -> Result<i32, Problem> {
    let value = serde_json::from_value(row.data()["revision"].clone())?;
    if value < 1 {
        return Err(Problem::Storage);
    }
    Ok(value)
}

fn stamp(item: Item) -> Result<Item, Problem> {
    let mut events = item.data()["events"].clone();
    events["updated"]["at"] = json!(event_time(&events["updated"]["at"])?);
    Ok(item.with_field("events", events)?)
}

fn project(store: &mut impl Collection, tenant: &str, season: &Item) -> Result<View, Problem> {
    if season.key() != &season_key(tenant)? || !flag(season, "coachGrant")? {
        return Err(Problem::NotFound);
    }
    let team = season.key().parent().ok_or(Problem::Storage)?;
    active(store, &team.parent().ok_or(Problem::Storage)?)?;
    active(store, &team)?;
    let rows = store.children("registration", Some(season.key()), LIMIT + 1, 0)?;
    if rows.len() > LIMIT {
        return Err(Problem::TooLarge);
    }

    let mut seen = HashSet::new();
    let mut players = Vec::new();
    for row in rows {
        if !row.data()["events"]["deleted"]["at"].is_null() || !flag(&row, "registered")? {
            continue;
        }
        let key = row.key();
        if key.parent().as_ref() != Some(season.key())
            || key.kt() != "registration"
            || !matches!(key.pk(), Id::Number(n) if (0..=i64::from(i32::MAX)).contains(n))
        {
            return Err(Problem::Storage);
        }
        let player = row.reference("player")?.ok_or(Problem::Storage)?;
        // One active registration per player in a season. Reject an ambiguous join.
        if player.kt() != "player"
            || player.parent().is_some()
            || !matches!(player.pk(), Id::Text(s) if !s.trim().is_empty() && s.len() <= 64)
            || !seen.insert(player.clone())
        {
            return Err(Problem::Storage);
        }
        let suspension = active(store, &key.child("suspension", 0)?)?;
        let clearance = active(store, &key.child("clearance", 0)?)?;
        if flag(&suspension, "inEffect")? || !flag(&clearance, "approved")? {
            continue;
        }
        let identity = active(store, &player)?;
        let name = identity.data()["name"].as_str().ok_or(Problem::Storage)?;
        if identity.data()["tenant"] != tenant || name.trim().is_empty() || name.len() > 80 {
            return Err(Problem::Storage);
        }
        // Copy just the public identities and display name, never the decisions.
        players.push(Member {
            registration: serde_json::from_value(json!(key))?,
            player: serde_json::from_value(json!(player))?,
            name: name.to_owned(),
        });
    }
    players.sort_by_key(|member| member.registration.pk);
    Ok(View {
        view: "eligible-roster/1".into(),
        tenant: tenant.into(),
        team: TEAM.into(),
        season: SEASON.into(),
        revision: revision(season)?,
        count: players.len() as i32,
        players,
    })
}

fn submit(
    store: &mut impl Store,
    season: &Item,
    view: &View,
    lineup: Lineup,
) -> Result<(), Problem> {
    if lineup.expected_revision < 1 || lineup.players.is_empty() || lineup.players.len() > LIMIT {
        return Err(Problem::Invalid);
    }
    if lineup.expected_revision != view.revision
        || !view
            .players
            .iter()
            .map(|p| &p.player.pk)
            .eq(&lineup.players)
    {
        return Err(Problem::Conflict);
    }
    // A repeated submission rechecks authorization and the *entire* current lineup.
    // Compare-and-replace the same owner row as every correction and grant change.
    let receipt = json!({"revision":view.revision,"players":lineup.players});
    if season.data()["lastSubmission"] != receipt {
        let updated = stamp(season.with_field("lastSubmission", receipt)?)?;
        store.replace(season, &updated)?;
    }
    Ok(())
}

impl Roster {
    pub async fn open(url: &str, coach: Coach) -> Result<Self, Problem> {
        Ok(Self {
            store: DemoDb::prepare(url, "fjell_roster".into(), fixture::items).await?,
            tenant: match coach {
                Coach::North => TENANT,
                Coach::South => "south",
            },
        })
    }

    async fn roster(
        &self,
        tenant: &str,
        team: &str,
        season: &str,
        proposal: Option<Lineup>,
    ) -> Result<View, Problem> {
        if tenant != self.tenant || team != TEAM || season != SEASON {
            return Err(Problem::NotFound);
        }
        let coach = self.tenant;
        self.store
            .run(move |tx| {
                let mut store = PostgresStore(tx);
                let owner = active(&mut store, &season_key(coach)?)?;
                let view = project(&mut store, coach, &owner)?;
                if let Some(lineup) = proposal {
                    submit(&mut store, &owner, &view, lineup)?;
                }
                Ok(view)
            })
            .await
    }

    /// Host-only correction, serialized with submissions by replacing the same season.
    pub async fn decide(&self, expected: i32, decision: Decision) -> Result<i32, Problem> {
        let tenant = self.tenant;
        self.store
            .run(move |tx| {
                let mut store = PostgresStore(tx);
                let season = active(&mut store, &season_key(tenant)?)?;
                if revision(&season)? != expected {
                    return Err(Problem::Conflict);
                }
                let granted = flag(&season, "coachGrant")?;
                let next = match decision {
                    Decision::Correct if granted => {
                        for number in [0, 1] {
                            let key = season
                                .key()
                                .child("registration", number)?
                                .child("suspension", 0)?;
                            let before = active(&mut store, &key)?;
                            let after = before
                                .with_field("inEffect", json!(!flag(&before, "inEffect")?))?;
                            store.replace(&before, &stamp(after)?)?;
                        }
                        season.clone()
                    }
                    Decision::Revoke if granted => {
                        season.with_field("coachGrant", Value::Bool(false))?
                    }
                    Decision::Restore if !granted => {
                        season.with_field("coachGrant", Value::Bool(true))?
                    }
                    _ => return Err(Problem::Conflict),
                };
                let revision = expected.checked_add(1).ok_or(Problem::Conflict)?;
                let updated = stamp(next.with_field("revision", json!(revision))?)?;
                store.replace(&season, &updated)?;
                if !matches!(decision, Decision::Revoke) {
                    // Invalid decisions or ambiguous references roll back the whole change.
                    project(&mut store, tenant, &updated)?;
                }
                Ok(revision)
            })
            .await
    }
}
