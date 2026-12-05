CREATE TABLE filament_events (
    id INTEGER PRIMARY KEY,
    request TEXT NOT NULL UNIQUE,
    expense_id INTEGER NOT NULL REFERENCES expenses(id),
    grams INTEGER NOT NULL CHECK(grams BETWEEN 1 AND 1000000000),
    kind TEXT NOT NULL CHECK(kind IN ('Used','Waste','Return')),
    used_on TEXT NOT NULL,
    note TEXT NOT NULL,
    CHECK(kind <> 'Return' OR length(trim(note)) > 0)
);

CREATE INDEX filament_events_expense ON filament_events(expense_id);

CREATE VIEW filament_stock AS
SELECT e.id AS expense_id, e.supplier, e.material, e.colour, e.spent_on, e.quantity, e.spool_grams, e.cents,
    e.quantity * e.spool_grams AS bought_grams,
    e.quantity * e.spool_grams - COALESCE((
        SELECT SUM(CASE WHEN f.kind = 'Return' THEN -f.grams ELSE f.grams END)
        FROM filament_events f WHERE f.expense_id = e.id
    ), 0) AS remaining_grams
FROM expenses e
WHERE e.category = 'Filament' AND e.spool_grams IS NOT NULL;
