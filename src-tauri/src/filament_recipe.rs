use crate::store::Result;
use serde::Deserialize;
use sqlx::SqliteConnection;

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
