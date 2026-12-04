ALTER TABLE expenses ADD COLUMN material TEXT CHECK(material IS NULL OR length(material) <= 100);
ALTER TABLE expenses ADD COLUMN colour TEXT CHECK(colour IS NULL OR length(colour) <= 100);
ALTER TABLE expenses ADD COLUMN spool_grams INTEGER CHECK(spool_grams IS NULL OR spool_grams BETWEEN 1 AND 100000);
ALTER TABLE expenses ADD COLUMN order_reference TEXT CHECK(order_reference IS NULL OR length(order_reference) <= 100);
ALTER TABLE expenses ADD COLUMN order_total INTEGER CHECK(order_total IS NULL OR order_total BETWEEN 1 AND 100000000);
CREATE UNIQUE INDEX expenses_supplier_order ON expenses(supplier COLLATE NOCASE, order_reference COLLATE NOCASE) WHERE order_reference IS NOT NULL;
