CREATE TABLE supplier_orders (
    id INTEGER PRIMARY KEY,
    supplier TEXT NOT NULL,
    reference TEXT,
    spent_on TEXT NOT NULL,
    subtotal INTEGER NOT NULL CHECK(subtotal > 0),
    shipping INTEGER NOT NULL CHECK(shipping >= 0),
    fingerprint TEXT NOT NULL,
    CHECK(length(fingerprint) > 0)
);
CREATE UNIQUE INDEX supplier_orders_reference
ON supplier_orders(supplier COLLATE NOCASE, reference COLLATE NOCASE) WHERE reference IS NOT NULL;
CREATE UNIQUE INDEX supplier_orders_paste
ON supplier_orders(supplier COLLATE NOCASE, spent_on, fingerprint) WHERE reference IS NULL;
ALTER TABLE expenses ADD COLUMN supplier_order_id INTEGER REFERENCES supplier_orders(id);
ALTER TABLE expenses ADD COLUMN stock_image TEXT;
