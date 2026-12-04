use crate::store::Result;
use serde::Deserialize;
use sqlx::SqliteConnection;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct RecipeLine {
    material: String,
    colour: String,
    centigrams: i64,
}

pub async fn replace(
    db: &mut SqliteConnection,
    product: i64,
    lines: Vec<RecipeLine>,
) -> Result<()> {
    if lines.len() > 40 {
        return Err("Use up to 40 filament recipe lines per product.".into());
    }
    sqlx::query("DELETE FROM filament_recipes WHERE product_id=?")
        .bind(product)
        .execute(&mut *db)
        .await?;
    for line in lines {
        if !["PETG", "PLA"].contains(&line.material.as_str())
            || line.colour.trim().is_empty()
            || line.colour.trim().len() > 100
            || !(1..=10_000_000).contains(&line.centigrams)
        {
            return Err("Enter a material, colour and positive recipe weight.".into());
        }
        sqlx::query(
            "INSERT INTO filament_recipes(product_id,material,colour,centigrams) VALUES(?,?,?,?)",
        )
        .bind(product)
        .bind(line.material)
        .bind(line.colour.trim())
        .bind(line.centigrams)
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

pub async fn deduct(
    db: &mut SqliteConnection,
    order: i64,
    sold_on: &str,
    choices: &BTreeMap<i64, String>,
) -> Result<()> {
    let items: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT product,name,qty FROM order_items WHERE order_id=? ORDER BY product",
    )
    .bind(order)
    .fetch_all(&mut *db)
    .await?;
    for (product, name, qty) in items {
        let rows: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT material,colour,centigrams FROM filament_recipes WHERE product_id=? ORDER BY material,colour",
        )
        .bind(product).fetch_all(&mut *db).await?;
        if rows.is_empty() {
            continue;
        }
        let mut recipes = BTreeMap::<String, Vec<(String, i64)>>::new();
        for (material, colour, weight) in rows {
            recipes
                .entry(material)
                .or_default()
                .push((colour, weight * qty));
        }
        let choice = choices.get(&product).filter(|value| !value.is_empty());
        let mut best = None;
        for (material, recipe) in recipes {
            if choice.is_some_and(|selected| selected != &material) {
                continue;
            }
            let mut plan = Vec::new();
            let mut oldest: Option<(String, i64)> = None;
            let mut possible = true;
            for (colour, mut needed) in recipe {
                let lots: Vec<(i64, String, i64)> = sqlx::query_as(
                    "SELECT expense_id,spent_on,remaining_cg FROM filament_stock
                     WHERE material=? COLLATE NOCASE AND colour=? COLLATE NOCASE
                       AND spent_on<=? AND remaining_cg>0 ORDER BY spent_on,expense_id",
                )
                .bind(&material)
                .bind(&colour)
                .bind(sold_on)
                .fetch_all(&mut *db)
                .await?;
                for (id, purchased, available) in lots {
                    if needed == 0 {
                        break;
                    }
                    let take = needed.min(available);
                    needed -= take;
                    plan.push((id, take));
                    let key = (purchased, id);
                    if oldest.as_ref().is_none_or(|current| &key < current) {
                        oldest = Some(key);
                    }
                }
                if needed != 0 {
                    possible = false;
                    break;
                }
            }
            if let Some(key) = oldest.filter(|_| possible) {
                if best.as_ref().is_none_or(|(current, _)| &key < current) {
                    best = Some((key, plan));
                }
            }
        }
        let Some((_, plan)) = best else {
            return Err(format!("Insufficient matching filament for {name}. Choose a material with enough stock in every recipe colour.").into());
        };
        for (lot, weight) in plan {
            sqlx::query("INSERT INTO sale_filament(order_id,product_id,expense_id,used_on,centigrams) VALUES(?,?,?,?,?)")
                .bind(order).bind(product).bind(lot).bind(sold_on).bind(weight)
                .execute(&mut *db).await?;
        }
    }
    Ok(())
}
