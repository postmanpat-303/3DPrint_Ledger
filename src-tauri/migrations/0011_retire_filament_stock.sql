ALTER TABLE expenses ADD COLUMN stock_retired INTEGER NOT NULL DEFAULT 0 CHECK (stock_retired IN (0, 1));

CREATE VIEW active_filament_stock AS
SELECT stock.* FROM filament_stock stock
JOIN expenses e ON e.id=stock.expense_id
WHERE e.stock_retired=0;
