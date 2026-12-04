use crate::store::{date, method, money, Result};
use serde::Deserialize;
use sqlx::SqliteConnection;

#[derive(Deserialize)]
pub struct SupplierImport {
    reference: Option<String>,
    spent_on: String,
    method: String,
    subtotal: i64,
    shipping: i64,
    total: i64,
    lines: Vec<Line>,
}

#[derive(Deserialize)]
struct Line {
    material: String,
    colour: String,
    quantity: i64,
    spool_grams: i64,
    merchandise: i64,
    image: Option<String>,
}

pub async fn save(db: &mut SqliteConnection, order: SupplierImport) -> Result<i64> {
    let supplier = "Geeetech";
    let date = date(&order.spent_on)?;
    let method = method(&order.method)?;
    let reference = order
        .reference
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if reference.is_some_and(|s| s.len() > 100)
        || order.lines.is_empty()
        || order.lines.len() > 100
        || money(order.subtotal)? == 0
        || money(order.shipping)? + order.subtotal != money(order.total)?
    {
        return Err("Check the supplier order totals and order number.".into());
    }

    let mut keys = Vec::new();
    let mut subtotal = 0;
    for line in &order.lines {
        if !(1..=10_000).contains(&line.quantity)
            || !(1..=100_000).contains(&line.spool_grams)
            || money(line.merchandise)? == 0
            || [line.material.trim(), line.colour.trim()]
                .iter()
                .any(|value| value.is_empty() || value.len() > 100)
            || line
                .image
                .as_deref()
                .is_some_and(|url| !url.starts_with("https://cdn.shopify.com/") || url.len() > 2048)
        {
            return Err("Check each filament line before importing.".into());
        }
        subtotal += line.merchandise;
        keys.push((
            line.material.trim().to_lowercase(),
            line.colour.trim().to_lowercase(),
            line.quantity,
            line.spool_grams,
            line.merchandise,
        ));
    }
    if subtotal != order.subtotal {
        return Err("Filament line amounts do not match the order subtotal.".into());
    }
    keys.sort_unstable();
    let fingerprint = serde_json::to_string(&(order.total, keys))?;
    let duplicate: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM supplier_orders WHERE supplier=? COLLATE NOCASE
        AND ((reference=? COLLATE NOCASE) OR (spent_on=? AND fingerprint=? AND (reference IS NULL OR ? IS NULL))))
        OR EXISTS(SELECT 1 FROM expenses WHERE supplier=? COLLATE NOCASE AND order_reference=? COLLATE NOCASE)",
    )
    .bind(supplier).bind(reference).bind(date).bind(&fingerprint).bind(reference)
    .bind(supplier).bind(reference).fetch_one(&mut *db).await?;
    if duplicate {
        return Err("This Geeetech order is already recorded.".into());
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO supplier_orders(supplier,reference,spent_on,subtotal,shipping,fingerprint) VALUES(?,?,?,?,?,?) RETURNING id",
    )
    .bind(supplier).bind(reference).bind(date).bind(subtotal).bind(order.shipping).bind(fingerprint)
    .fetch_one(&mut *db).await?;

    let mut running = 0;
    let mut allocated = 0;
    for line in order.lines {
        running += line.merchandise;
        let share = (running * order.total + subtotal / 2) / subtotal;
        let cents = share - allocated;
        allocated = share;
        sqlx::query("INSERT INTO expenses(category,supplier,spent_on,cents,quantity,method,material,colour,spool_grams,supplier_order_id,stock_image)
            VALUES('Filament',?,?,?,?,?,?,?,?,?,?)")
            .bind(supplier).bind(date).bind(cents).bind(line.quantity).bind(method)
            .bind(line.material.trim()).bind(line.colour.trim()).bind(line.spool_grams).bind(id).bind(line.image)
            .execute(&mut *db).await?;
    }
    Ok(id)
}
