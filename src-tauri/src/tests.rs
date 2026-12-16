use super::{backup, csv_text, save_csv, store};
use serde_json::{json, Value};
use sqlx::SqlitePool;

#[test]
fn report_exports_save_all_three_csvs_without_overwriting() {
    let dir = tempfile::tempdir().unwrap();
    let data = json!({"orders": [], "payments": [], "expenses": []});
    for (kind, report) in [
        ("orders", "sales"),
        ("payments", "receipts"),
        ("expenses", "expenses"),
    ] {
        let first = save_csv(dir.path(), &data, kind, "2026-12").unwrap();
        assert_eq!(first, dir.path().join(format!("{report}-2026-12.csv")));
        let bytes = std::fs::read(&first).unwrap();
        assert!(bytes.starts_with(b"\xEF\xBB\xBF"));
        assert!(bytes.len() > 3);

        std::fs::write(&first, b"existing export").unwrap();
        let second = save_csv(dir.path(), &data, kind, "2026-12").unwrap();
        assert_eq!(second, dir.path().join(format!("{report}-2026-12 (2).csv")));
        assert_eq!(std::fs::read(&first).unwrap(), b"existing export");
        assert_eq!(std::fs::read(second).unwrap(), bytes);
    }
    assert!(save_csv(dir.path(), &data, "orders", "../bad").is_err());
}

#[tokio::test]
async fn printer_fleet_is_idempotent_and_profiles_store_measured_values() {
    let dir = tempfile::tempdir().unwrap();
    let db = store::open(&dir.path().join("live.sqlite")).await.unwrap();
    for _ in 0..2 {
        store::mutate(&db, "printer_fleet", json!({}))
            .await
            .unwrap();
    }
    let state = store::snapshot(&db).await.unwrap();
    let printers = state["printers"].as_array().unwrap();
    assert_eq!(printers.len(), 5);
    assert_eq!(
        printers
            .iter()
            .filter(|p| p["model"] == "Snapmaker U1")
            .count(),
        2
    );
    assert!(printers.iter().all(|p| p["measured_watts"].is_null()));
    let id = store::mutate(&db, "printer", json!({
        "name":"Test printer","model":"Test machine","printer_url":"","build_volume":"200 x 200 x 200",
        "measured_watts":95,"purchase_cents":20000,"wear_cents":10,"notes":"Test maintenance","remove_photo":false
    })).await.unwrap();
    let state = store::snapshot(&db).await.unwrap();
    let machine = state["printers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == id)
        .unwrap();
    assert_eq!(machine["measured_watts"], 95);
    assert_eq!(machine["purchase_cents"], 20000);
}

#[tokio::test]
async fn geeetech_import_allocates_shipping_and_adds_to_existing_stock_groups() {
    let dir = tempfile::tempdir().unwrap();
    let db = store::open(&dir.path().join("live.sqlite")).await.unwrap();
    store::mutate(
        &db,
        "expense",
        json!({
            "category":"Filament","supplier":"Example","spent_on":"2026-12-01",
            "cents":1000,"quantity":1,"method":"Other","remove_receipt":false,
            "material":"PETG","colour":"Green","spool_grams":1000
        }),
    )
    .await
    .unwrap();
    let purchase = json!({
        "reference":"EXAMPLE-001","spent_on":"2026-12-02","method":"Other",
        "subtotal":3185,"shipping":1095,"total":4280,"lines":[
            {"material":"PETG","colour":"Green","quantity":2,"spool_grams":1000,"merchandise":2190,
             "image":"https://cdn.shopify.com/green.jpg"},
            {"material":"PETG","colour":"Pink","quantity":1,"spool_grams":1000,"merchandise":995}
        ]
    });
    let id = store::mutate(&db, "supplier_import", purchase.clone())
        .await
        .unwrap();
    assert!(store::mutate(&db, "supplier_import", purchase.clone())
        .await
        .is_err());
    let mut invalid = purchase;
    invalid["reference"] = json!("EXAMPLE-002");
    invalid["lines"][1]["merchandise"] = json!(994);
    assert!(store::mutate(&db, "supplier_import", invalid)
        .await
        .is_err());
    let state = store::snapshot(&db).await.unwrap();
    assert_eq!(state["supplier_orders"].as_array().unwrap().len(), 1);
    assert_eq!(state["supplier_orders"][0]["total"], 4280);
    let lines = state["expenses"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["supplier_order_id"] == id)
        .collect::<Vec<_>>();
    assert_eq!(lines[0]["cents"], 2943);
    assert_eq!(lines[1]["cents"], 1337);
    assert_eq!(lines[0]["stock_image"], "https://cdn.shopify.com/green.jpg");
    let green: i64 = sqlx::query_scalar(
        "SELECT SUM(remaining_grams) FROM filament_stock WHERE material='PETG' AND colour='Green'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(green, 3000);
}

async fn fixture(db: &SqlitePool) -> (i64, i64) {
    let product = store::mutate(db, "product", json!({
        "name":"Test print","price":1500,"archived":false,"remove_photo":false,
        "file":{"mime":"image/png","data":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVQIHWP4z8DwHwAFgAI/ScLbtAAAAABJRU5ErkJggg=="}
    })).await.unwrap();
    let reseller = store::mutate(db, "reseller", json!({
        "person":"Test Contact","business":"Test Shop","address":"","phone":"","email":"","notes":"",
        "method":"Revolut","archived":false,"assignments":[{"product":product,"price":1105}]
    })).await.unwrap();
    (reseller, product)
}
async fn order(db: &SqlitePool, reseller: i64, product: i64, request: &str) -> i64 {
    store::mutate(
        db,
        "order",
        json!({
            "request":request,"reseller":reseller,"ordered_on":"2026-12-01",
            "items":[{"product":product,"qty":2}]
        }),
    )
    .await
    .unwrap()
}
async fn balance(db: &SqlitePool, id: i64) -> (i64, i64) {
    sqlx::query_as("SELECT total,paid FROM order_balances WHERE id=?")
        .bind(id)
        .fetch_one(db)
        .await
        .unwrap()
}

#[tokio::test]
async fn sales_leave_stock_alone_and_manual_use_crosses_lots() {
    let dir = tempfile::tempdir().unwrap();
    let db = store::open(&dir.path().join("live.sqlite")).await.unwrap();
    let (reseller, product) = fixture(&db).await;
    store::mutate(
        &db,
        "product",
        json!({
            "id":product,"name":"Test print","price":1500,"archived":false,"remove_photo":false,
            "recipes":[
                {"material":"PETG","colour":"Cream","centigrams":6631},
                {"material":"PETG","colour":"Green","centigrams":5234},
                {"material":"PLA","colour":"Cream","centigrams":6000},
                {"material":"PLA","colour":"Green","centigrams":5000}
            ]
        }),
    )
    .await
    .unwrap();
    let purchase = |material, colour, weight, day| {
        json!({
            "supplier":"Example","category":"Filament","material":material,"colour":colour,
            "spent_on":day,"spool_grams":weight,"quantity":1,"cents":1000,"method":"Other","remove_receipt":false
        })
    };
    let old = store::mutate(&db, "expense", purchase("PETG", "green", 100, "2026-12-01"))
        .await
        .unwrap();
    let next = store::mutate(
        &db,
        "expense",
        purchase("PETG", "Green", 1000, "2026-12-02"),
    )
    .await
    .unwrap();
    let pla = store::mutate(&db, "expense", purchase("PLA", "Green", 1000, "2026-12-01"))
        .await
        .unwrap();
    let sale_id = order(&db, reseller, product, "recipe-order").await;
    let sale = json!({"id":sale_id,"sold_on":"2026-12-04","payment":{"paid_on":"2026-12-04","method":"Cash","expected":2210}});
    for _ in 0..2 {
        store::mutate(&db, "sale", sale.clone()).await.unwrap();
    }
    let state = store::snapshot(&db).await.unwrap();
    assert!(state["filament_events"].as_array().unwrap().is_empty());
    let use_stock = |grams| json!({"request":"green-usage","lots":[next,old],"grams":grams,"used_on":"2026-12-04"});
    assert!(store::mutate(&db, "filament_use", use_stock(1200))
        .await
        .is_err());
    let first = store::mutate(&db, "filament_use", use_stock(1000))
        .await
        .unwrap();
    assert_eq!(
        store::mutate(&db, "filament_use", use_stock(1000))
            .await
            .unwrap(),
        first
    );
    let left: Vec<(i64, i64)> =
        sqlx::query_as("SELECT expense_id,remaining_cg FROM filament_stock ORDER BY expense_id")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(left, vec![(old, 0), (next, 10000), (pla, 100000)]);
    assert_eq!(balance(&db, sale_id).await, (2210, 2210));
    let state = store::snapshot(&db).await.unwrap();
    assert_eq!(state["filament_events"].as_array().unwrap().len(), 2);
}
fn payment(reseller: i64, request: &str, lines: Value) -> Value {
    json!({"request":request,"reseller":reseller,"paid_on":"2026-12-04","method":"Cash","note":"Test adjustment","lines":lines})
}

#[tokio::test]
async fn atomic_sale_and_idempotent_order_and_receipt() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("live.sqlite");
    let db = store::open(&path).await.unwrap();
    let (reseller, product) = fixture(&db).await;
    let id = order(&db, reseller, product, "first").await;
    assert_eq!(id, order(&db, reseller, product, "first").await);
    let stale = json!({"id":id,"sold_on":"2026-12-02","fulfilled_on":"2026-12-02",
        "payment":{"paid_on":"2026-12-03","method":"Revolut","expected":100}});
    assert!(store::mutate(&db, "sale", stale).await.is_err());
    let data = store::snapshot(&db).await.unwrap();
    assert!(data["orders"][0]["sold_on"].is_null());
    assert_eq!(data["orders"][0]["items"][0]["fulfilled"], 0);
    let correct = json!({"id":id,"sold_on":"2026-12-02","fulfilled_on":"2026-12-02",
        "payment":{"paid_on":"2026-12-03","method":"Revolut","expected":2210}});
    for _ in 0..2 {
        store::mutate(&db, "sale", correct.clone()).await.unwrap();
    }
    db.close().await;
    let db = store::open(&path).await.unwrap();
    let data = store::snapshot(&db).await.unwrap();
    assert_eq!(data["payments"].as_array().unwrap().len(), 1);
    assert_eq!(data["payments"][0]["paid_on"], "2026-12-03");
    assert_eq!(data["orders"][0]["sold_on"], "2026-12-02");
    assert_eq!(data["orders"][0]["status"], "Fulfilled");
    assert_eq!(balance(&db, id).await, (2210, 2210));
}

#[tokio::test]
async fn deposits_delayed_combined_and_refunded_payments_keep_original_prices() {
    let dir = tempfile::tempdir().unwrap();
    let db = store::open(&dir.path().join("live.sqlite")).await.unwrap();
    let (r, p) = fixture(&db).await;
    let first = order(&db, r, p, "first").await;
    let second = order(&db, r, p, "second").await;
    store::mutate(
        &db,
        "fulfil",
        json!({"id":first,"fulfilled_on":"2026-12-02",
        "items":[{"product":p,"qty":1}]}),
    )
    .await
    .unwrap();
    store::mutate(
        &db,
        "payment",
        payment(
            r,
            "payment:deposit",
            json!([{"order_id":first,"amount":210}]),
        ),
    )
    .await
    .unwrap();
    store::mutate(
        &db,
        "sale",
        json!({"id":first,"sold_on":"2026-12-03","fulfilled_on":"2026-12-03",
        "payment":{"paid_on":"2026-12-03","method":"Revolut","expected":2000}}),
    )
    .await
    .unwrap();
    store::mutate(
        &db,
        "sale",
        json!({"id":second,"sold_on":"2026-12-03","fulfilled_on":null,"payment":null}),
    )
    .await
    .unwrap();
    assert_eq!(balance(&db, second).await, (2210, 0));
    store::mutate(
        &db,
        "payment",
        payment(
            r,
            "payment:refund",
            json!([{"order_id":first,"amount":-300}]),
        ),
    )
    .await
    .unwrap();
    let invalid = payment(
        r,
        "payment:invalid",
        json!([{"order_id":first,"amount":100},{"order_id":second,"amount":2211}]),
    );
    assert!(store::mutate(&db, "payment", invalid).await.is_err());
    assert_eq!(balance(&db, first).await, (2210, 1910));
    let combined = payment(
        r,
        "payment:combined",
        json!([{"order_id":first,"amount":300},{"order_id":second,"amount":605}]),
    );
    for _ in 0..2 {
        store::mutate(&db, "payment", combined.clone())
            .await
            .unwrap();
    }
    assert_eq!(balance(&db, first).await, (2210, 2210));
    assert_eq!(balance(&db, second).await, (2210, 605));
    store::mutate(
        &db,
        "product",
        json!({"id":p,"name":"Renamed","price":9000,"archived":false,"remove_photo":false}),
    )
    .await
    .unwrap();
    assert_eq!(balance(&db, second).await, (2210, 605));
    let ledger = store::snapshot(&db).await.unwrap();
    assert_eq!(ledger["orders"][0]["items"][0]["name"], "Test print");
    assert_eq!(ledger["payments"].as_array().unwrap().len(), 4);
}

#[tokio::test]
async fn published_backup_restores_photo_receipt_and_settings_into_clean_database() {
    let dir = tempfile::tempdir().unwrap();
    let db = store::open(&dir.path().join("live.sqlite")).await.unwrap();
    let (r, p) = fixture(&db).await;
    order(&db, r, p, "first").await;
    store::mutate(
        &db,
        "expense",
        json!({"supplier":"Test, Supplier","category":"Parts","spent_on":"2026-12-03",
        "cents":885,"quantity":1,"method":"Cash","remove_receipt":false,
        "file":{"mime":"application/pdf","data":"JVBERi0xLjQK"}}),
    )
    .await
    .unwrap();
    backup::setting(&db, "backup_folder", "test-folder")
        .await
        .unwrap();
    let stage = dir.path().join(backup::name());
    backup::snapshot(&db, &stage).await.unwrap();
    assert!(backup::publish(&stage, &dir.path().join("offline"))
        .await
        .is_err());
    assert_eq!(order(&db, r, p, "second").await, 2);
    let nas = dir.path().join("nas");
    tokio::fs::create_dir(&nas).await.unwrap();
    let published = backup::publish(&stage, &nas).await.unwrap();
    let clean = store::open(&dir.path().join("clean.sqlite")).await.unwrap();
    let safety = dir.path().join("safety.ledger");
    backup::restore(&clean, &published, &safety).await.unwrap();
    let data = store::snapshot(&clean).await.unwrap();
    assert_eq!(data["orders"].as_array().unwrap().len(), 1);
    assert_eq!(data["expenses"][0]["cents"], 885);
    assert_eq!(data["settings"]["backup_folder"], "test-folder");
    let photo = data["products"][0]["photo"].as_i64().unwrap();
    let receipt = data["expenses"][0]["receipt"].as_i64().unwrap();
    assert_eq!(
        store::file(&clean, photo).await.unwrap()["mime"],
        "image/png"
    );
    assert_eq!(
        store::file(&clean, receipt).await.unwrap()["data"],
        "JVBERi0xLjQK"
    );
    assert!(csv_text(&data, "expenses", "2026-12")
        .unwrap()
        .contains("\"Test, Supplier\""));
    assert!(safety.is_file());
    let invalid = dir.path().join("invalid.ledger");
    tokio::fs::write(&invalid, b"invalid").await.unwrap();
    assert!(
        backup::restore(&clean, &invalid, &dir.path().join("unexpected.ledger"))
            .await
            .is_err()
    );
    assert_eq!(store::snapshot(&clean).await.unwrap(), data);
}

#[tokio::test]
async fn prior_backup_restores_and_filament_details_preserve_the_amount_paid() {
    let dir = tempfile::tempdir().unwrap();
    let staged = dir.path().join("old.ledger");
    let mut previous = sqlx::migrate!();
    previous.migrations.to_mut().truncate(1);
    let old = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&staged)
                .create_if_missing(true),
        )
        .await
        .unwrap();
    previous.run(&old).await.unwrap();
    sqlx::query("INSERT INTO expenses(category,supplier,spent_on,cents,quantity,method) VALUES('Filament','Legacy supplier','2026-12-01',1200,1,'Other')")
        .execute(&old).await.unwrap();
    old.close().await;

    let db = store::open(&dir.path().join("current.sqlite"))
        .await
        .unwrap();
    backup::restore(&db, &staged, &dir.path().join("safety.ledger"))
        .await
        .unwrap();
    let state = store::snapshot(&db).await.unwrap();
    assert_eq!(state["expenses"][0]["cents"], 1200);
    assert!(state["expenses"][0]["spool_grams"].is_null());
    let input = json!({
        "supplier":"Example online supplier","category":"Filament","spent_on":"2026-12-02",
        "cents":2546,"quantity":2,"method":"Other","remove_receipt":false,
        "material":"PETG","colour":"Cream","spool_grams":1000,
        "order_reference":"TEST-001","order_total":2546
    });
    let id = store::mutate(&db, "expense", input.clone()).await.unwrap();
    assert!(store::mutate(&db, "expense", input).await.is_err());
    let state = store::snapshot(&db).await.unwrap();
    let e = &state["expenses"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap();
    assert_eq!(e["cents"], 2546);
    assert_eq!(e["quantity"], 2);
    assert_eq!(e["spool_grams"], 1000);
    assert_eq!(e["material"], "PETG");
    assert_eq!(e["colour"], "Cream");
    assert_eq!(e["order_reference"], "TEST-001");
    assert_eq!(e["order_total"], 2546);
}

#[tokio::test]
async fn filament_purchase_tracks_usage_waste_and_bounded_returns() {
    let dir = tempfile::tempdir().unwrap();
    let db = store::open(&dir.path().join("live.sqlite")).await.unwrap();
    let mut purchase = json!({
        "supplier":"Example shop","category":"Filament","spent_on":"2026-12-01",
        "cents":2546,"quantity":2,"method":"Other","remove_receipt":false,
        "material":"PETG","colour":"Cream","spool_grams":1000
    });
    let id = store::mutate(&db, "expense", purchase.clone())
        .await
        .unwrap();
    let event = |request, grams, kind, note| {
        json!({
            "request":request,"expense_id":id,"grams":grams,"kind":kind,
            "used_on":"2026-12-02","note":note
        })
    };
    let mut before_purchase = event("early", 1, "Used", "");
    before_purchase["used_on"] = json!("2026-11-30");
    assert!(store::mutate(&db, "filament_event", before_purchase)
        .await
        .is_err());
    let used = event("print-1", 980, "Used", "Test print");
    let movement = store::mutate(&db, "filament_event", used.clone())
        .await
        .unwrap();
    assert_eq!(
        store::mutate(&db, "filament_event", used).await.unwrap(),
        movement
    );
    store::mutate(&db, "filament_event", event("waste-1", 100, "Waste", ""))
        .await
        .unwrap();
    assert!(
        store::mutate(&db, "filament_event", event("too-much", 921, "Used", ""))
            .await
            .is_err()
    );
    assert!(
        store::mutate(&db, "filament_event", event("no-reason", 25, "Return", ""))
            .await
            .is_err()
    );
    assert!(store::mutate(
        &db,
        "filament_event",
        event("too-much-back", 1081, "Return", "Test correction")
    )
    .await
    .is_err());
    purchase["id"] = json!(id);
    purchase["quantity"] = json!(1);
    assert!(store::mutate(&db, "expense", purchase).await.is_err());
    store::mutate(
        &db,
        "filament_event",
        event("correction-1", 20, "Return", "Test correction"),
    )
    .await
    .unwrap();
    let ledger = store::snapshot(&db).await.unwrap();
    assert_eq!(ledger["filament"][0]["bought_grams"], 2000);
    assert_eq!(ledger["filament"][0]["remaining_grams"], 940);
    assert_eq!(ledger["filament_events"].as_array().unwrap().len(), 3);
    assert_eq!(ledger["expenses"].as_array().unwrap().len(), 1);
    assert_eq!(ledger["expenses"][0]["cents"], 2546);

    let stage = dir.path().join("stock.ledger");
    backup::snapshot(&db, &stage).await.unwrap();
    let restored = store::open(&dir.path().join("restore.sqlite"))
        .await
        .unwrap();
    backup::restore(&restored, &stage, &dir.path().join("safety.ledger"))
        .await
        .unwrap();
    let restored_ledger = store::snapshot(&restored).await.unwrap();
    assert_eq!(restored_ledger["filament"], ledger["filament"]);
    assert_eq!(
        restored_ledger["filament_events"],
        ledger["filament_events"]
    );
}

#[tokio::test]
async fn product_estimates_follow_prices_but_sold_items_keep_their_cost() {
    let dir = tempfile::tempdir().unwrap();
    let db = store::open(&dir.path().join("live.sqlite")).await.unwrap();
    let (reseller, product) = fixture(&db).await;
    let printer = store::mutate(
        &db,
        "printer",
        json!({
            "name":"Test","model":"Test","printer_url":"","build_volume":"","measured_watts":200,
            "wear_cents":15,"notes":"","remove_photo":false
        }),
    )
    .await
    .unwrap();
    store::mutate(&db, "energy_rate", json!({"rate":3022}))
        .await
        .unwrap();
    store::mutate(
        &db,
        "product",
        json!({
            "id":product,"name":"Test print","price":1500,"archived":false,"remove_photo":false,
            "packaging_cents":10,"labour_cents":20,"cost_material":"PETG",
            "print_estimate":{"printer_id":printer,"plate_seconds":7200,"plate_items":2},
            "recipes":[{"material":"PETG","colour":"Green","centigrams":10000},
                       {"material":"PLA","colour":"Green","centigrams":10000}]
        }),
    )
    .await
    .unwrap();
    let state = store::snapshot(&db).await.unwrap();
    assert!(state["unit_costs"][0]["total"].is_null());
    let buy = |price, day| {
        json!({
            "supplier":"Example","category":"Filament","material":"PETG","colour":"green",
            "spent_on":day,"spool_grams":1000,"quantity":1,"cents":price,"method":"Other","remove_receipt":false
        })
    };
    store::mutate(&db, "expense", buy(2000, "2026-12-01"))
        .await
        .unwrap();
    let id = order(&db, reseller, product, "cost-case").await;
    store::mutate(
        &db,
        "sale",
        json!({"id":id,"sold_on":"2026-12-02","payment":null,"fulfilled_on":null}),
    )
    .await
    .unwrap();
    store::mutate(&db, "expense", buy(3000, "2026-12-03"))
        .await
        .unwrap();
    let state = store::snapshot(&db).await.unwrap();
    assert_eq!(state["unit_costs"][0]["total"], 351);
    assert_eq!(state["orders"][0]["items"][0]["sale_cost_cents"], 251);
}
