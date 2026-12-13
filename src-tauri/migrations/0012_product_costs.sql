ALTER TABLE products ADD COLUMN packaging_cents INTEGER NOT NULL DEFAULT 0 CHECK(packaging_cents BETWEEN 0 AND 100000000);
ALTER TABLE products ADD COLUMN labour_cents INTEGER NOT NULL DEFAULT 0 CHECK(labour_cents BETWEEN 0 AND 100000000);
ALTER TABLE products ADD COLUMN cost_material TEXT CHECK(cost_material IN ('PLA','PETG'));
ALTER TABLE order_items ADD COLUMN sale_cost_cents INTEGER;

-- Existing products with two recipes require an explicit choice.
UPDATE products SET cost_material=(
    SELECT MIN(material) FROM filament_recipes WHERE product_id=products.id
    HAVING COUNT(DISTINCT material)=1
);

CREATE VIEW product_colour_costs AS
SELECT r.product_id,r.material,r.colour,r.centigrams,
    r.centigrams * 1.0 * e.cents / (100 * e.quantity * e.spool_grams) AS cents
FROM filament_recipes r JOIN products p ON p.id=r.product_id AND p.cost_material=r.material
LEFT JOIN expenses e ON e.id=(
    SELECT id FROM expenses
    WHERE category='Filament' AND stock_retired=0 AND spool_grams>0 AND quantity>0
      AND trim(material)=trim(r.material) COLLATE NOCASE
      AND trim(colour)=trim(r.colour) COLLATE NOCASE
    ORDER BY spent_on DESC,id DESC LIMIT 1
);

CREATE VIEW product_unit_costs AS
WITH materials AS (
    SELECT product_id,
        CASE WHEN count(*)=count(cents) THEN CAST(round(sum(cents)) AS INTEGER) END AS filament,
        json_group_array(json_object('colour',colour,'centigrams',centigrams,'cents',cents)) AS colours
    FROM product_colour_costs GROUP BY product_id
), parts AS (
    SELECT p.id,p.packaging_cents,p.labour_cents,m.filament,m.colours,
        CAST(round(t.plate_seconds * 1.0 * pr.measured_watts * CAST(s.value AS INTEGER)
          / (360000000.0 * t.plate_items)) AS INTEGER) AS electricity,
        CAST(round(t.plate_seconds * 1.0 * coalesce(pr.wear_cents,0)
          / (3600 * t.plate_items)) AS INTEGER) AS wear
    FROM products p
    LEFT JOIN materials m ON m.product_id=p.id
    LEFT JOIN product_print_estimates t ON t.product_id=p.id
    LEFT JOIN printers pr ON pr.id=t.printer_id
    LEFT JOIN settings s ON s.key='electricity_rate_10000'
)
SELECT *,filament+electricity+wear+packaging_cents+labour_cents AS total FROM parts;

-- Freeze the estimate in the sale transaction. Earlier sales remain unknown.
CREATE TRIGGER capture_sale_unit_cost AFTER UPDATE OF sold_on ON orders
WHEN OLD.sold_on IS NULL AND NEW.sold_on IS NOT NULL
BEGIN
    UPDATE order_items SET sale_cost_cents=(
        SELECT total FROM product_unit_costs WHERE id=order_items.product
    ) WHERE order_id=NEW.id;
END;
