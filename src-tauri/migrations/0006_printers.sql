CREATE TABLE printers (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE,
    model TEXT NOT NULL,
    printer_url TEXT NOT NULL DEFAULT '',
    build_volume TEXT NOT NULL DEFAULT '',
    measured_watts INTEGER CHECK(measured_watts BETWEEN 1 AND 100000),
    purchase_cents INTEGER CHECK(purchase_cents >= 0),
    wear_cents INTEGER CHECK(wear_cents >= 0),
    notes TEXT NOT NULL DEFAULT '',
    photo INTEGER REFERENCES attachments(id)
);
