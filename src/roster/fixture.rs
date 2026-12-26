//! Synthetic records. Both tenants use registration zero in the same team and season.
use super::*;

fn item(key: &Key, mut fields: Value) -> Result<Item, Problem> {
    let at = "2026-11-02T09:15:00.000Z";
    fields["key"] = json!(key);
    fields["events"] = json!({
        "created": {"at": at}, "updated": {"at": at}, "deleted": {"at": null}
    });
    Ok(Item::new(fields)?)
}

pub(super) fn items() -> Result<Vec<Item>, Problem> {
    let mut rows = Vec::new();
    for tenant in [TENANT, "south"] {
        let season = season_key(tenant)?;
        let team = season.parent().ok_or(Problem::Storage)?;
        rows.push(item(&Key::new("tenant", tenant)?, json!({}))?);
        rows.push(item(&team, json!({}))?);
        rows.push(item(&season, json!({"revision":1, "coachGrant":true}))?);
        for (number, name) in ["Mina Dahl", "Liv Soto", "Theo Voss", "Sam Lee", "Noa Hill"]
            .into_iter()
            .enumerate()
        {
            let (id, name) = if tenant == TENANT {
                (number.to_string(), name.to_owned())
            } else {
                (format!("away-{number}"), format!("Away {number}"))
            };
            let player = Key::new("player", id)?;
            let registration = season.child("registration", number as i64)?;
            rows.push(item(&player, json!({"name":name,"tenant":tenant}))?);
            rows.push(item(
                &registration,
                json!({
                    "registered":number != 3, "refs":{"player":{"key":player}}
                }),
            )?);
            rows.push(item(
                &registration.child("suspension", 0)?,
                json!({"inEffect":number == 1}),
            )?);
            rows.push(item(
                &registration.child("clearance", 0)?,
                json!({"approved":number != 4, "privateNote":"restricted fixture"}),
            )?);
        }
    }
    Ok(rows)
}
