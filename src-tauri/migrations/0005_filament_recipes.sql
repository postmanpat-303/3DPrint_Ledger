CREATE TABLE filament_recipes (
    product_id INTEGER NOT NULL REFERENCES products(id),
    material TEXT NOT NULL CHECK(material IN ('PETG','PLA')),
    colour TEXT NOT NULL COLLATE NOCASE CHECK(length(trim(colour)) BETWEEN 1 AND 100),
    centigrams INTEGER NOT NULL CHECK(centigrams BETWEEN 1 AND 10000000),
    PRIMARY KEY(product_id, material, colour)
);

CREATE TABLE sale_filament (
    id INTEGER PRIMARY KEY,
    order_id INTEGER NOT NULL,
    product_id INTEGER NOT NULL,
    expense_id INTEGER NOT NULL REFERENCES expenses(id),
    used_on TEXT NOT NULL,
    centigrams INTEGER NOT NULL CHECK(centigrams > 0),
    FOREIGN KEY(order_id, product_id) REFERENCES order_items(order_id, product)
);
CREATE INDEX sale_filament_expense ON sale_filament(expense_id);

DROP VIEW filament_stock;
CREATE VIEW filament_stock AS
WITH lots AS (
    SELECT e.id AS expense_id, e.supplier, e.material, e.colour, e.spent_on, e.quantity, e.spool_grams, e.cents,
      e.quantity * e.spool_grams AS bought_grams,
      COALESCE((SELECT SUM(CASE WHEN f.kind='Return' THEN -f.grams ELSE f.grams END)
        FROM filament_events f WHERE f.expense_id=e.id),0) AS manual_used_grams,
      COALESCE((SELECT SUM(s.centigrams) FROM sale_filament s WHERE s.expense_id=e.id),0) AS sale_centigrams
    FROM expenses e WHERE e.category='Filament' AND e.spool_grams IS NOT NULL
)
SELECT *, (bought_grams-manual_used_grams)*100-sale_centigrams AS remaining_cg,
    CASE WHEN sale_centigrams % 100 = 0 THEN bought_grams-manual_used_grams-sale_centigrams/100
         ELSE ((bought_grams-manual_used_grams)*100-sale_centigrams)/100.0 END AS remaining_grams
FROM lots;
