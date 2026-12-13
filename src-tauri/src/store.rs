use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    SqliteConnection, SqlitePool,
};
use std::path::Path;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub const METHODS: [&str; 3] = ["Cash", "Revolut", "Other"];

pub async fn open(path: &Path) -> Result<SqlitePool> {
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(true)
                .foreign_keys(true)
                .busy_timeout(std::time::Duration::from_secs(5)),
        )
        .await?;
    sqlx::migrate!().run(&db).await?;
    Ok(db)
}

fn required(value: &str) -> Result<&str> {
    let value = value.trim();
    if value.is_empty() || value.len() > 1000 {
        return Err("Enter a name of 1-1000 bytes.".into());
    }
    Ok(value)
}
pub(crate) fn date(value: &str) -> Result<&str> {
    let parsed = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")?;
    if parsed.to_string() != value || value.len() != 10 {
        return Err("Use a valid calendar date.".into());
    }
    Ok(value)
}
pub(crate) fn method(value: &str) -> Result<&str> {
    if !METHODS.contains(&value) {
        return Err("Select Cash, Revolut or Other.".into());
    }
    Ok(value)
}
pub(crate) fn money(value: i64) -> Result<i64> {
    if !(0..=100_000_000).contains(&value) {
        return Err("Enter an amount between ?0 and ?1,000,000.".into());
    }
    Ok(value)
}

#[derive(Deserialize)]
struct Reseller {
    id: Option<i64>,
    person: String,
    business: String,
    address: String,
    phone: String,
    email: String,
    notes: String,
    method: String,
    archived: bool,
    assignments: Vec<Assignment>,
}
#[derive(Deserialize)]
struct Assignment {
    product: i64,
    price: Option<i64>,
}
#[derive(Deserialize)]
struct FileInput {
    mime: String,
    data: String,
}
#[derive(Deserialize)]
struct Product {
    id: Option<i64>,
    name: String,
    price: i64,
    archived: bool,
    file: Option<FileInput>,
    remove_photo: bool,
    recipes: Option<Vec<crate::filament_recipe::RecipeLine>>,
    print_estimate: Option<PrintEstimate>,
    packaging_cents: Option<i64>,
    labour_cents: Option<i64>,
    cost_material: Option<String>,
}
#[derive(Deserialize)]
struct PrintEstimate {
    printer_id: Option<i64>,
    plate_seconds: Option<i64>,
    plate_items: Option<i64>,
}
#[derive(Deserialize)]
struct Printer {
    id: Option<i64>,
    name: String,
    model: String,
    printer_url: String,
    build_volume: String,
    measured_watts: Option<i64>,
    purchase_cents: Option<i64>,
    wear_cents: Option<i64>,
    notes: String,
    file: Option<FileInput>,
    remove_photo: bool,
}
#[derive(Deserialize)]
struct Order {
    request: String,
    reseller: i64,
    ordered_on: String,
    #[serde(default)]
    notes: String,
    items: Vec<Item>,
}
#[derive(Deserialize)]
struct Item {
    product: i64,
    qty: i64,
    #[serde(default)]
    teams: std::collections::BTreeMap<String, i64>,
}
#[derive(Deserialize)]
struct Sale {
    id: i64,
    sold_on: String,
    fulfilled_on: Option<String>,
    payment: Option<SalePayment>,
}
#[derive(Deserialize)]
struct SalePayment {
    paid_on: String,
    method: String,
    expected: i64,
}
#[derive(Deserialize)]
struct Payment {
    request: String,
    reseller: i64,
    paid_on: String,
    method: String,
    note: String,
    lines: Vec<Allocation>,
}
#[derive(Deserialize)]
struct Allocation {
    order_id: i64,
    amount: i64,
}
#[derive(Deserialize)]
struct Expense {
    id: Option<i64>,
    category: String,
    supplier: String,
    spent_on: String,
    cents: i64,
    quantity: i64,
    method: String,
    file: Option<FileInput>,
    remove_receipt: bool,
    material: Option<String>,
    colour: Option<String>,
    spool_grams: Option<i64>,
    order_reference: Option<String>,
    order_total: Option<i64>,
}
#[derive(Deserialize)]
struct FilamentEvent {
    request: String,
    expense_id: i64,
    grams: i64,
    kind: String,
    used_on: String,
    note: String,
}
#[derive(Deserialize)]
struct Fulfil {
    id: i64,
    fulfilled_on: String,
    items: Vec<Item>,
}

async fn attachment(db: &mut SqliteConnection, file: FileInput, pdf: bool) -> Result<i64> {
    if file.data.len() > 14_000_000 {
        return Err("Choose a file up to 10 MB.".into());
    }
    let bytes = STANDARD.decode(file.data)?;
    let valid = match file.mime.as_str() {
        "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "image/jpeg" => bytes.starts_with(b"\xff\xd8\xff"),
        "image/webp" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
        "application/pdf" => pdf && bytes.starts_with(b"%PDF-"),
        _ => false,
    };
    if !valid || bytes.len() > 10 * 1024 * 1024 {
        return Err("Choose a supported image or PDF up to 10 MB.".into());
    }
    Ok(
        sqlx::query("INSERT INTO attachments(mime,bytes) VALUES(?,?)")
            .bind(file.mime)
            .bind(bytes)
            .execute(db)
            .await?
            .last_insert_rowid(),
    )
}
pub async fn file(db: &SqlitePool, id: i64) -> Result<Value> {
    let (mime, bytes): (String, Vec<u8>) =
        sqlx::query_as("SELECT mime,bytes FROM attachments WHERE id=?")
            .bind(id)
            .fetch_one(db)
            .await?;
    Ok(json!({"mime":mime,"data":STANDARD.encode(bytes)}))
}
async fn audit(db: &mut SqliteConnection, action: &str, id: i64, details: &str) -> Result<()> {
    sqlx::query("INSERT INTO audit(action,entity,details) VALUES(?,?,?)")
        .bind(action)
        .bind(id)
        .bind(details)
        .execute(db)
        .await?;
    Ok(())
}
async fn allocate(db: &mut SqliteConnection, p: Payment) -> Result<i64> {
    if let Some(id) = sqlx::query_scalar("SELECT id FROM payments WHERE request=?")
        .bind(&p.request)
        .fetch_optional(&mut *db)
        .await?
    {
        return Ok(id);
    }
    let mut total = 0i64;
    let mut seen = std::collections::HashSet::new();
    let refund = p.lines.first().is_some_and(|line| line.amount < 0);
    if p.lines.is_empty() || (refund && p.note.trim().is_empty()) {
        return Err("Enter allocations and include a reason for a refund.".into());
    }
    for line in &p.lines {
        let (owner, amount, paid): (i64, i64, i64) =
            sqlx::query_as("SELECT reseller,total,paid FROM order_balances WHERE id=?")
                .bind(line.order_id)
                .fetch_one(&mut *db)
                .await?;
        if owner != p.reseller
            || !seen.insert(line.order_id)
            || line.amount == 0
            || (line.amount < 0) != refund
            || line.amount < -paid
            || line.amount > amount - paid
        {
            return Err("Check each allocation against its order balance.".into());
        }
        total = total
            .checked_add(line.amount)
            .ok_or("Payment is too large.")?;
    }
    let id = sqlx::query(
        "INSERT INTO payments(request,reseller,paid_on,method,amount,note) VALUES(?,?,?,?,?,?)",
    )
    .bind(required(&p.request)?)
    .bind(p.reseller)
    .bind(date(&p.paid_on)?)
    .bind(method(&p.method)?)
    .bind(total)
    .bind(&p.note)
    .execute(&mut *db)
    .await?
    .last_insert_rowid();
    for line in p.lines {
        sqlx::query("INSERT INTO payment_allocations VALUES(?,?,?)")
            .bind(id)
            .bind(line.order_id)
            .bind(line.amount)
            .execute(&mut *db)
            .await?;
    }
    audit(db, if refund { "refund" } else { "receipt" }, id, &p.note).await?;
    Ok(id)
}
async fn fulfil(db: &mut SqliteConnection, data: Fulfil) -> Result<()> {
    date(&data.fulfilled_on)?;
    if data.items.is_empty() {
        return Err("Enter a quantity to fulfil.".into());
    }
    for item in data.items {
        let left: i64 = sqlx::query_scalar("SELECT qty-COALESCE((SELECT SUM(qty) FROM fulfilments f WHERE f.order_id=i.order_id AND f.product=i.product),0) FROM order_items i WHERE order_id=? AND product=?")
            .bind(data.id).bind(item.product).fetch_one(&mut *db).await?;
        if !(1..=left).contains(&item.qty) {
            return Err("Fulfilled quantity exceeds the remaining quantity.".into());
        }
        sqlx::query("INSERT INTO fulfilments(order_id,product,qty,fulfilled_on) VALUES(?,?,?,?)")
            .bind(data.id)
            .bind(item.product)
            .bind(item.qty)
            .bind(&data.fulfilled_on)
            .execute(&mut *db)
            .await?;
    }
    sqlx::query("UPDATE orders SET status='Fulfilled' WHERE id=? AND
        (SELECT SUM(qty) FROM order_items WHERE order_id=?)=(SELECT SUM(qty) FROM fulfilments WHERE order_id=?)")
        .bind(data.id).bind(data.id).bind(data.id).execute(&mut *db).await?;
    audit(db, "fulfilment", data.id, &data.fulfilled_on).await
}

pub async fn mutate(db: &SqlitePool, action: &str, data: Value) -> Result<i64> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let id = match action {
        "energy_rate" => {
            let rate = data["rate"]
                .as_i64()
                .filter(|rate| (0..=1_000_000).contains(rate))
                .ok_or("Enter an electricity rate from 0 to 100 EUR/kWh.")?;
            sqlx::query(
                "INSERT INTO settings(key,value) VALUES('electricity_rate_10000',?)
                ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            )
            .bind(rate.to_string())
            .execute(&mut *tx)
            .await?;
            0_i64
        }
        "printer_fleet" => {
            for (name, model, url, volume) in crate::printers::FLEET {
                sqlx::query("INSERT INTO printers(name,model,printer_url,build_volume) VALUES(?,?,?,?) ON CONFLICT(name) DO NOTHING")
                    .bind(name).bind(model).bind(url).bind(volume).execute(&mut *tx).await?;
            }
            0_i64
        }
        "printer" => {
            let p: Printer = serde_json::from_value(data)?;
            let link = p.printer_url.trim();
            if !link.is_empty()
                && !reqwest::Url::parse(link).is_ok_and(|url| {
                    url.scheme() == "https"
                        && url.host_str().is_some()
                        && url.username().is_empty()
                        && url.password().is_none()
                })
            {
                return Err("Use an HTTPS product link.".into());
            }
            let photo = match p.file {
                Some(file) => Some(attachment(&mut tx, file, false).await?),
                None => None,
            };
            sqlx::query_scalar("INSERT INTO printers(id,name,model,printer_url,build_volume,measured_watts,purchase_cents,wear_cents,notes,photo)
                VALUES(?,?,?,?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET name=excluded.name,model=excluded.model,
                printer_url=excluded.printer_url,build_volume=excluded.build_volume,measured_watts=excluded.measured_watts,
                purchase_cents=excluded.purchase_cents,wear_cents=excluded.wear_cents,notes=excluded.notes,
                photo=CASE WHEN ? THEN NULL ELSE COALESCE(excluded.photo,printers.photo) END RETURNING id")
                .bind(p.id).bind(required(&p.name)?).bind(required(&p.model)?).bind(link).bind(p.build_volume.trim())
                .bind(p.measured_watts).bind(p.purchase_cents.map(money).transpose()?).bind(p.wear_cents.map(money).transpose()?)
                .bind(p.notes.trim()).bind(photo).bind(p.remove_photo).fetch_one(&mut *tx).await?
        }
        "reseller" => {
            let r: Reseller = serde_json::from_value(data)?;
            let id = sqlx::query_scalar::<_, i64>("INSERT INTO resellers(id,person,business,address,phone,email,notes,method,archived)
                VALUES(?,?,?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET person=excluded.person,business=excluded.business,address=excluded.address,
                phone=excluded.phone,email=excluded.email,notes=excluded.notes,method=excluded.method,archived=excluded.archived RETURNING id")
                .bind(r.id).bind(required(&r.person)?).bind(required(&r.business)?).bind(r.address).bind(r.phone)
                .bind(r.email).bind(r.notes).bind(method(&r.method)?).bind(r.archived).fetch_one(&mut *tx).await?;
            sqlx::query("DELETE FROM reseller_products WHERE reseller=?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            for a in r.assignments {
                sqlx::query("INSERT INTO reseller_products VALUES(?,?,?)")
                    .bind(id)
                    .bind(a.product)
                    .bind(a.price.map(money).transpose()?)
                    .execute(&mut *tx)
                    .await?;
            }
            id
        }
        "product" => {
            let p: Product = serde_json::from_value(data)?;
            let file = match p.file {
                Some(f) => Some(attachment(&mut tx, f, false).await?),
                None => None,
            };
            let id = sqlx::query_scalar(
                "INSERT INTO products(id,name,price,photo,archived) VALUES(?,?,?,?,?)
                ON CONFLICT(id) DO UPDATE SET name=excluded.name,price=excluded.price,
                photo=CASE WHEN ? THEN NULL ELSE COALESCE(excluded.photo,products.photo) END,
                archived=excluded.archived RETURNING id",
            )
            .bind(p.id)
            .bind(required(&p.name)?)
            .bind(money(p.price)?)
            .bind(file)
            .bind(p.archived)
            .bind(p.remove_photo)
            .fetch_one(&mut *tx)
            .await?;
            sqlx::query(
                "UPDATE products SET packaging_cents=COALESCE(?,packaging_cents),
                 labour_cents=COALESCE(?,labour_cents),cost_material=COALESCE(?,cost_material)
                 WHERE id=?",
            )
            .bind(p.packaging_cents.map(money).transpose()?)
            .bind(p.labour_cents.map(money).transpose()?)
            .bind(p.cost_material)
            .bind(id)
            .execute(&mut *tx)
            .await?;
            if let Some(lines) = p.recipes {
                crate::filament_recipe::replace(&mut tx, id, lines).await?;
            }
            if let Some(estimate) = p.print_estimate {
                if let Some(seconds) = estimate.plate_seconds {
                    sqlx::query("INSERT INTO product_print_estimates(product_id,printer_id,plate_seconds,plate_items)
                        VALUES(?,?,?,?) ON CONFLICT(product_id) DO UPDATE SET printer_id=excluded.printer_id,
                        plate_seconds=excluded.plate_seconds,plate_items=excluded.plate_items")
                        .bind(id).bind(estimate.printer_id).bind(seconds).bind(estimate.plate_items.unwrap_or(1))
                        .execute(&mut *tx).await?;
                } else {
                    sqlx::query("DELETE FROM product_print_estimates WHERE product_id=?")
                        .bind(id)
                        .execute(&mut *tx)
                        .await?;
                }
            }
            id
        }
        "order" => {
            let o: Order = serde_json::from_value(data)?;
            if let Some(id) = sqlx::query_scalar("SELECT id FROM orders WHERE request=?")
                .bind(&o.request)
                .fetch_optional(&mut *tx)
                .await?
            {
                return Ok(id);
            }
            if o.items.is_empty() || o.items.len() > 100 {
                return Err("Enter quantities for 1-100 products.".into());
            }
            let active: bool = sqlx::query_scalar("SELECT NOT archived FROM resellers WHERE id=?")
                .bind(o.reseller)
                .fetch_one(&mut *tx)
                .await?;
            if !active {
                return Err("This reseller is archived.".into());
            }
            let id = sqlx::query(
                "INSERT INTO orders(id,request,reseller,ordered_on,notes)
                 SELECT MAX(COALESCE((SELECT MAX(id) FROM orders),0),
                            COALESCE((SELECT MAX(entity) FROM audit WHERE action='delete_order'),0))+1,?,?,?,?",
            )
            .bind(required(&o.request)?)
            .bind(o.reseller)
            .bind(date(&o.ordered_on)?)
            .bind(o.notes.trim())
            .execute(&mut *tx)
            .await?
            .last_insert_rowid();
            for item in o.items {
                let (name, price): (String,i64) = sqlx::query_as("SELECT p.name,COALESCE(a.price,p.price) FROM reseller_products a
                    JOIN products p ON p.id=a.product WHERE a.reseller=? AND a.product=? AND NOT p.archived")
                    .bind(o.reseller).bind(item.product).fetch_one(&mut *tx).await?;
                if !item.teams.is_empty() {
                    let product_name = name.to_ascii_lowercase();
                    let team_total = item.teams.iter().try_fold(0i64, |total, (team, qty)| {
                        if team.trim().is_empty() || team.len() > 80 || *qty <= 0 {
                            return None;
                        }
                        total.checked_add(*qty)
                    });
                    if !product_name.contains("sport")
                        || !product_name.contains("telefon")
                        || !team_total.is_some_and(|total| total <= item.qty)
                    {
                        return Err(
                            "Check the football team quantities for the Sport Telefon boxes."
                                .into(),
                        );
                    }
                }
                sqlx::query("INSERT INTO order_items(order_id,product,name,qty,price,teams) VALUES(?,?,?,?,?,?)")
                    .bind(id)
                    .bind(item.product)
                    .bind(name)
                    .bind(item.qty)
                    .bind(price)
                    .bind(serde_json::to_string(&item.teams)?)
                    .execute(&mut *tx)
                    .await?;
            }
            id
        }
        "edit_order" | "delete_order" => {
            let id = data["id"].as_i64().ok_or("Missing order.")?;
            let snapshot: String = sqlx::query_scalar(
                "SELECT json_object('reseller',reseller,'ordered_on',ordered_on,'status',status,'notes',notes,
                    'items',json((SELECT json_group_array(json_object(
                        'product',product,'name',name,'qty',qty,'price',price,'teams',json(teams)))
                        FROM order_items WHERE order_id=orders.id)))
                 FROM orders WHERE id=? AND sold_on IS NULL AND status <> 'Fulfilled'
                    AND NOT EXISTS (SELECT 1 FROM fulfilments WHERE order_id=orders.id)
                    AND NOT EXISTS (SELECT 1 FROM payment_allocations WHERE order_id=orders.id)
                    AND NOT EXISTS (SELECT 1 FROM sale_filament WHERE order_id=orders.id)",
            )
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or("This order is missing or already has recorded sale, payment or fulfilment activity.")?;

            if action == "delete_order" {
                sqlx::query("DELETE FROM order_items WHERE order_id=?")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("DELETE FROM orders WHERE id=?")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
            } else {
                let ordered_on = data["ordered_on"].as_str().ok_or("Missing order date.")?;
                let notes = data["notes"].as_str().ok_or("Missing order notes.")?;
                let items: Vec<Item> = serde_json::from_value(data["items"].clone())?;
                for item in items {
                    if !(1..=100_000).contains(&item.qty) {
                        return Err("Enter a quantity from 1 to 100,000.".into());
                    }
                    if sqlx::query(
                        "UPDATE order_items SET qty=? WHERE order_id=? AND product=?
                           AND ? >= (SELECT COALESCE(SUM(value),0) FROM json_each(order_items.teams))",
                    )
                    .bind(item.qty)
                    .bind(id)
                    .bind(item.product)
                    .bind(item.qty)
                    .execute(&mut *tx)
                    .await?
                    .rows_affected() != 1
                    {
                        return Err("An item is missing or its quantity is below the team breakdown.".into());
                    }
                }
                sqlx::query("UPDATE orders SET ordered_on=?,notes=? WHERE id=?")
                    .bind(date(ordered_on)?)
                    .bind(notes.trim())
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
            }
            audit(&mut tx, action, id, &snapshot).await?;
            id
        }
        "retire_filament" | "restore_filament" => {
            let id = data["id"].as_i64().ok_or("Missing filament purchase.")?;
            let retired = action == "retire_filament";
            if sqlx::query(
                "UPDATE expenses SET stock_retired=? WHERE id=? AND category='Filament'
                 AND spool_grams IS NOT NULL AND stock_retired<>?",
            )
            .bind(retired)
            .bind(id)
            .bind(retired)
            .execute(&mut *tx)
            .await?
            .rows_affected()
                != 1
            {
                return Err(
                    "The filament purchase is missing or its stock status has changed.".into(),
                );
            }
            id
        }
        "reset_filament_stock" => sqlx::query(
            "UPDATE expenses SET stock_retired=1 WHERE category='Filament'
                 AND spool_grams IS NOT NULL AND stock_retired=0",
        )
        .execute(&mut *tx)
        .await?
        .rows_affected() as i64,
        "filament_details" => {
            let id = data["id"].as_i64().ok_or("Missing filament purchase.")?;
            let colour = data["colour"].as_str().ok_or("Missing colour.")?.trim();
            if colour.chars().count() > 100 {
                return Err("Enter a colour of up to 100 characters.".into());
            }
            let file: Option<FileInput> = serde_json::from_value(data["file"].clone())?;
            let remove_photo = data["remove_photo"].as_bool().unwrap_or(false);
            let photo = match file {
                Some(file) => Some(attachment(&mut tx, file, false).await?),
                None => None,
            };
            let replace_photo = remove_photo || photo.is_some();
            if sqlx::query(
                "UPDATE expenses SET colour=?,
                    stock_photo=CASE WHEN ? THEN ? ELSE stock_photo END,
                    stock_image=CASE WHEN ? THEN NULL ELSE stock_image END
                 WHERE id=? AND category='Filament'",
            )
            .bind((!colour.is_empty()).then_some(colour))
            .bind(replace_photo)
            .bind(photo)
            .bind(replace_photo)
            .bind(id)
            .execute(&mut *tx)
            .await?
            .rows_affected()
                != 1
            {
                return Err("Filament purchase not found.".into());
            }
            id
        }
        "order_notes" => {
            let id = data["id"].as_i64().ok_or("Missing order.")?;
            let notes = data["notes"].as_str().ok_or("Missing order notes.")?;
            if sqlx::query("UPDATE orders SET notes=? WHERE id=?")
                .bind(notes.trim())
                .bind(id)
                .execute(&mut *tx)
                .await?
                .rows_affected()
                == 0
            {
                return Err("Order not found.".into());
            }
            id
        }
        "status" => {
            let id = data["id"].as_i64().ok_or("Missing order.")?;
            let status = data["status"].as_str().ok_or("Missing status.")?;
            if !["Ordered", "Printing", "Ready"].contains(&status) {
                return Err("Select an open production status.".into());
            }
            if sqlx::query("UPDATE orders SET status=? WHERE id=? AND status<>'Fulfilled'")
                .bind(status)
                .bind(id)
                .execute(&mut *tx)
                .await?
                .rows_affected()
                != 1
            {
                return Err("Only open orders can change production status.".into());
            }
            id
        }
        "fulfil" => {
            let f: Fulfil = serde_json::from_value(data)?;
            let id = f.id;
            fulfil(&mut tx, f).await?;
            id
        }
        "sale" => {
            let s: Sale = serde_json::from_value(data)?;
            let (reseller, total, paid, sold): (i64, i64, i64, Option<String>) =
                sqlx::query_as("SELECT reseller,total,paid,sold_on FROM order_balances WHERE id=?")
                    .bind(s.id)
                    .fetch_one(&mut *tx)
                    .await?;
            if sold.is_some() {
                return Ok(s.id);
            }
            sqlx::query("UPDATE orders SET sold_on=? WHERE id=?")
                .bind(date(&s.sold_on)?)
                .bind(s.id)
                .execute(&mut *tx)
                .await?;
            if let Some(fulfilled_on) = s.fulfilled_on {
                let items = sqlx::query_as::<_, (i64,i64)>("SELECT product,qty-COALESCE((SELECT SUM(f.qty) FROM fulfilments f WHERE f.order_id=i.order_id AND f.product=i.product),0)
                    FROM order_items i WHERE order_id=?").bind(s.id).fetch_all(&mut *tx).await?.into_iter()
                    .filter(|&(_,qty)| qty > 0).map(|(product,qty)| Item {product,qty,teams:Default::default()}).collect::<Vec<_>>();
                if !items.is_empty() {
                    fulfil(
                        &mut tx,
                        Fulfil {
                            id: s.id,
                            fulfilled_on,
                            items,
                        },
                    )
                    .await?;
                }
            }
            if let Some(p) = s.payment {
                if p.expected != total - paid {
                    return Err("The remaining balance changed. Refresh and confirm again.".into());
                }
                if p.expected > 0 {
                    allocate(
                        &mut tx,
                        Payment {
                            request: format!("sale:{}", s.id),
                            reseller,
                            paid_on: p.paid_on,
                            method: p.method,
                            note: String::new(),
                            lines: vec![Allocation {
                                order_id: s.id,
                                amount: p.expected,
                            }],
                        },
                    )
                    .await?;
                }
            }
            s.id
        }
        "payment" => {
            let p: Payment = serde_json::from_value(data)?;
            if !p.request.starts_with("payment:") {
                return Err("Invalid payment reference.".into());
            }
            allocate(&mut tx, p).await?
        }
        "filament_use" => {
            let request = format!(
                "group:{}",
                required(data["request"].as_str().unwrap_or_default())?
            );
            if let Some(id) = sqlx::query_scalar("SELECT id FROM filament_events WHERE request=?")
                .bind(&request)
                .fetch_optional(&mut *tx)
                .await?
            {
                return Ok(id);
            }
            let mut grams = data["grams"]
                .as_i64()
                .filter(|g| (1..=1_000_000_000).contains(g))
                .ok_or("Enter a positive weight in kilograms.")?;
            let used_on = date(data["used_on"].as_str().unwrap_or_default())?;
            let ids: Vec<i64> = serde_json::from_value(data["lots"].clone())?;
            let lots: Vec<(i64, i64, Option<String>, Option<String>)> = sqlx::query_as(
                "SELECT expense_id,remaining_cg/100,material,colour FROM active_filament_stock
                 WHERE expense_id IN (SELECT value FROM json_each(?)) AND spent_on<=?
                   AND remaining_cg>=100 ORDER BY spent_on,expense_id",
            )
            .bind(serde_json::to_string(&ids)?)
            .bind(used_on)
            .fetch_all(&mut *tx)
            .await?;
            let mut first = None;
            let mut group = None;
            for (lot, available, material, colour) in lots {
                if grams == 0 {
                    break;
                }
                let key = (
                    material.unwrap_or_default().trim().to_lowercase(),
                    colour.unwrap_or_default().trim().to_lowercase(),
                );
                if let Some(group) = &group {
                    if group != &key {
                        return Err("Choose stock of one material and colour.".into());
                    }
                } else {
                    group = Some(key);
                }
                let used = grams.min(available);
                let part = if first.is_none() {
                    request.clone()
                } else {
                    format!("{request}:{lot}")
                };
                let id = sqlx::query(
                    "INSERT INTO filament_events(request,expense_id,grams,kind,used_on,note)
                     VALUES(?,?,?,'Used',?,'')",
                )
                .bind(part)
                .bind(lot)
                .bind(used)
                .bind(used_on)
                .execute(&mut *tx)
                .await?
                .last_insert_rowid();
                first.get_or_insert(id);
                grams -= used;
            }
            if grams != 0 {
                return Err("There is not enough matching filament in stock on that date.".into());
            }
            first.ok_or("Choose a filament stock group.")?
        }
        "filament_event" => {
            let event: FilamentEvent = serde_json::from_value(data)?;
            if let Some(id) = sqlx::query_scalar("SELECT id FROM filament_events WHERE request=?")
                .bind(&event.request)
                .fetch_optional(&mut *tx)
                .await?
            {
                return Ok(id);
            }
            if !(1..=1_000_000_000).contains(&event.grams) {
                return Err("Enter a positive whole number of grams.".into());
            }
            let (manual_used, remaining, purchased_on): (i64, i64, String) = sqlx::query_as(
                "SELECT manual_used_grams,remaining_cg/100,spent_on FROM active_filament_stock WHERE expense_id=?",
            )
            .bind(event.expense_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or("This purchase has no tracked filament weight.")?;
            let used_on = date(&event.used_on)?;
            if used_on < purchased_on.as_str() {
                return Err("Stock activity cannot be dated before its purchase.".into());
            }
            match event.kind.as_str() {
                "Used" | "Waste" if event.grams <= remaining => {}
                "Return" if event.grams <= manual_used && !event.note.trim().is_empty() => {}
                "Used" | "Waste" => {
                    return Err("This purchase has less filament remaining than that.".into())
                }
                "Return" => {
                    return Err(
                        "Enter a reason and return no more than the weight already deducted."
                            .into(),
                    )
                }
                _ => return Err("Choose a valid stock action.".into()),
            }
            sqlx::query_scalar("INSERT INTO filament_events(request,expense_id,grams,kind,used_on,note) VALUES(?,?,?,?,?,?) RETURNING id")
                .bind(required(&event.request)?).bind(event.expense_id).bind(event.grams)
                .bind(event.kind).bind(used_on).bind(event.note.trim())
                .fetch_one(&mut *tx).await?
        }
        "supplier_import" => {
            crate::supplier_import::save(&mut tx, serde_json::from_value(data)?).await?
        }
        "expense" => {
            let e: Expense = serde_json::from_value(data)?;
            if let Some(id) = e.id {
                let imported: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM expenses WHERE id=? AND supplier_order_id IS NOT NULL)")
                    .bind(id).fetch_one(&mut *tx).await?;
                if imported {
                    return Err("This expense is part of an imported supplier order.".into());
                }
            }
            let (material, colour, spool_grams) = if e.category == "Filament" {
                (
                    e.material
                        .as_deref()
                        .map(str::trim)
                        .filter(|text| !text.is_empty()),
                    e.colour
                        .as_deref()
                        .map(str::trim)
                        .filter(|text| !text.is_empty()),
                    e.spool_grams,
                )
            } else {
                (None, None, None)
            };
            let bought_grams = spool_grams
                .map(|grams| {
                    grams
                        .checked_mul(e.quantity)
                        .filter(|total| (1..=9_000_000_000_000_000).contains(total))
                        .ok_or("The total filament weight is out of range.")
                })
                .transpose()?;
            if let Some(id) = e.id {
                let (first_event, deducted): (Option<String>,i64) = sqlx::query_as(
                    "SELECT MIN(used_on),COALESCE(SUM(weight),0) FROM (
                     SELECT used_on, CASE WHEN kind='Return' THEN -grams*100 ELSE grams*100 END AS weight FROM filament_events WHERE expense_id=?
                     UNION ALL SELECT used_on,centigrams FROM sale_filament WHERE expense_id=?)",
                )
                .bind(id)
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
                if first_event
                    .as_deref()
                    .is_some_and(|first| e.spent_on.as_str() > first)
                {
                    return Err(
                        "The purchase date cannot follow its recorded stock activity.".into(),
                    );
                }
                if first_event.is_some()
                    && !bought_grams.is_some_and(|weight| weight * 100 >= deducted)
                {
                    return Err("This purchase has stock activity. Keep a filament weight at least as large as the weight already deducted.".into());
                }
            }
            let order_total = e.order_total;
            let order_reference = e
                .order_reference
                .as_deref()
                .map(str::trim)
                .filter(|text| !text.is_empty() && order_total.is_some());
            if let Some(reference) = order_reference {
                let duplicate: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM expenses WHERE supplier=? COLLATE NOCASE AND order_reference=? COLLATE NOCASE AND id<>COALESCE(?,0))")
                    .bind(e.supplier.trim()).bind(reference).bind(e.id).fetch_one(&mut *tx).await?;
                if duplicate {
                    return Err("This supplier order is already linked to an expense.".into());
                }
            }
            let file = match e.file {
                Some(f) => Some(attachment(&mut tx, f, true).await?),
                None => None,
            };
            sqlx::query_scalar("INSERT INTO expenses(id,category,supplier,spent_on,cents,quantity,method,receipt,material,colour,spool_grams,order_reference,order_total) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)
                ON CONFLICT(id) DO UPDATE SET category=excluded.category,supplier=excluded.supplier,spent_on=excluded.spent_on,
                cents=excluded.cents,quantity=excluded.quantity,method=excluded.method,
                material=excluded.material,colour=excluded.colour,spool_grams=excluded.spool_grams,
                order_reference=excluded.order_reference,order_total=excluded.order_total,
                receipt=CASE WHEN ? THEN NULL ELSE COALESCE(excluded.receipt,expenses.receipt) END RETURNING id")
                .bind(e.id).bind(e.category).bind(required(&e.supplier)?).bind(date(&e.spent_on)?).bind(money(e.cents)?)
                .bind(e.quantity).bind(method(&e.method)?).bind(file).bind(material).bind(colour).bind(spool_grams)
                .bind(order_reference).bind(order_total).bind(e.remove_receipt).fetch_one(&mut *tx).await?
        }
        _ => return Err("Unknown ledger action.".into()),
    };
    if !["payment", "fulfil", "edit_order", "delete_order"].contains(&action) {
        audit(&mut tx, action, id, "").await?;
    }
    if ["expense", "product", "printer", "filament_details"].contains(&action) {
        sqlx::query("DELETE FROM attachments WHERE id NOT IN (SELECT photo FROM products WHERE photo IS NOT NULL)
            AND id NOT IN (SELECT receipt FROM expenses WHERE receipt IS NOT NULL)
            AND id NOT IN (SELECT photo FROM printers WHERE photo IS NOT NULL)
            AND id NOT IN (SELECT stock_photo FROM expenses WHERE stock_photo IS NOT NULL)").execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(id)
}

pub async fn snapshot(db: &SqlitePool) -> Result<Value> {
    let statement = r#"SELECT json_object(
      'resellers',json((SELECT json_group_array(json_object('id',id,'person',person,'business',business,'address',address,
        'phone',phone,'email',email,'notes',notes,'method',method,'archived',archived)) FROM resellers ORDER BY business)),
      'products',json((SELECT json_group_array(json_object('id',id,'name',name,'price',price,'photo',photo,'archived',archived,
        'packaging_cents',packaging_cents,'labour_cents',labour_cents,'cost_material',cost_material)) FROM products)),
      'unit_costs',json((SELECT json_group_array(json_object('id',id,'filament',filament,
        'electricity',electricity,'wear',wear,'total',total,'colours',json(COALESCE(colours,'[]')))) FROM product_unit_costs)),
      'filament_recipes',json((SELECT json_group_array(json_object('product_id',product_id,'material',material,'colour',colour,'centigrams',centigrams))
        FROM filament_recipes)),
      'print_estimates',json((SELECT json_group_array(json_object('product_id',product_id,'printer_id',printer_id,
        'plate_seconds',plate_seconds,'plate_items',plate_items)) FROM product_print_estimates)),
      'printers',json((SELECT json_group_array(json_object('id',id,'name',name,'model',model,'printer_url',printer_url,
        'build_volume',build_volume,'measured_watts',measured_watts,'purchase_cents',purchase_cents,'wear_cents',wear_cents,'notes',notes,'photo',photo)) FROM printers)),
      'assignments',json((SELECT json_group_array(json_object('reseller',reseller,'product',product,'price',price)) FROM reseller_products)),
      'orders',json((SELECT json_group_array(json_object('id',id,'reseller',reseller,'business',business,'method',method,
        'ordered_on',ordered_on,'sold_on',sold_on,'notes',notes,'status',status,'total',total,'paid',paid,'items',json((
            SELECT json_group_array(json_object('product',i.product,'name',i.name,'qty',i.qty,'price',i.price,'sale_cost_cents',i.sale_cost_cents,'teams',json(i.teams),
              'fulfilled',COALESCE((SELECT SUM(f.qty) FROM fulfilments f WHERE f.order_id=i.order_id AND f.product=i.product),0)))
            FROM order_items i WHERE i.order_id=b.id)))) FROM (SELECT * FROM order_balances ORDER BY ordered_on DESC,id DESC) b)),
      'payments',json((SELECT json_group_array(json_object('id',id,'reseller',reseller,'paid_on',paid_on,'method',method,'amount',amount,'note',note,
        'lines',json((SELECT json_group_array(json_object('order_id',order_id,'amount',amount)) FROM payment_allocations WHERE payment=p.id)))) FROM payments p)),
      'expenses',json((SELECT json_group_array(json_object('id',id,'category',category,'supplier',supplier,'spent_on',spent_on,
        'cents',cents,'quantity',quantity,'method',method,'receipt',receipt,'material',material,'colour',colour,'spool_grams',spool_grams,'order_reference',order_reference,'order_total',order_total,
        'supplier_order_id',supplier_order_id,'stock_image',stock_image,'stock_photo',stock_photo)) FROM expenses)),
      'supplier_orders',json((SELECT json_group_array(json_object('id',id,'supplier',supplier,'reference',reference,
        'spent_on',spent_on,'subtotal',subtotal,'shipping',shipping,'total',subtotal+shipping)) FROM supplier_orders)),
      'filament',json((SELECT json_group_array(json_object('expense_id',expense_id,'supplier',supplier,'material',material,'colour',colour,'spent_on',spent_on,
        'quantity',quantity,'spool_grams',spool_grams,'cents',cents,'bought_grams',bought_grams,'remaining_grams',remaining_grams,'manual_used_grams',manual_used_grams,'stock_retired',stock_retired))
        FROM (SELECT stock.*, e.stock_retired FROM filament_stock stock
              JOIN expenses e ON e.id=stock.expense_id ORDER BY stock.spent_on,stock.expense_id))),
      'filament_events',json((SELECT json_group_array(json_object('id',id,'expense_id',expense_id,'grams',grams,'kind',kind,'used_on',used_on,'note',note))
        FROM (SELECT id,expense_id,grams,kind,used_on,note FROM filament_events
          UNION ALL SELECT -id,expense_id,centigrams/100.0,'Used',used_on,'Sale #'||order_id FROM sale_filament
          ORDER BY used_on DESC,id DESC))),
      'settings',json((SELECT json_group_object(key,value) FROM settings))
    )"#;
    let raw: String = sqlx::query_scalar(statement).fetch_one(db).await?;
    Ok(serde_json::from_str(&raw)?)
}
