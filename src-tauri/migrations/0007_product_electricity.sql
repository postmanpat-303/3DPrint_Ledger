CREATE TABLE product_print_estimates (
    product_id INTEGER PRIMARY KEY REFERENCES products(id),
    printer_id INTEGER REFERENCES printers(id),
    plate_seconds INTEGER NOT NULL CHECK(plate_seconds BETWEEN 1 AND 8640000),
    plate_items INTEGER NOT NULL CHECK(plate_items BETWEEN 1 AND 100000)
);
