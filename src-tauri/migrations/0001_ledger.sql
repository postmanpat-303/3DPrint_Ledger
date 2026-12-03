CREATE TABLE resellers (
 id INTEGER PRIMARY KEY, person TEXT NOT NULL, business TEXT NOT NULL,
 address TEXT NOT NULL, phone TEXT NOT NULL, email TEXT NOT NULL, notes TEXT NOT NULL,
 method TEXT NOT NULL CHECK(method IN ('Cash','Revolut','Other')),
 archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN (0,1))
);
CREATE TABLE attachments (
 id INTEGER PRIMARY KEY AUTOINCREMENT, mime TEXT NOT NULL CHECK(mime IN ('image/jpeg','image/png','image/webp','application/pdf')), bytes BLOB NOT NULL
);
CREATE TABLE products (
 id INTEGER PRIMARY KEY, name TEXT NOT NULL, price INTEGER NOT NULL CHECK(price>=0),
 photo INTEGER REFERENCES attachments, archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN (0,1))
);
CREATE TABLE reseller_products (
 reseller INTEGER NOT NULL REFERENCES resellers, product INTEGER NOT NULL REFERENCES products,
 price INTEGER CHECK(price>=0), PRIMARY KEY(reseller,product)
);
CREATE TABLE orders (
 id INTEGER PRIMARY KEY, request TEXT NOT NULL UNIQUE, reseller INTEGER NOT NULL REFERENCES resellers,
 ordered_on TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'Ordered' CHECK(status IN ('Ordered','Printing','Ready','Fulfilled')),
 sold_on TEXT
);
CREATE TABLE order_items (
 order_id INTEGER NOT NULL REFERENCES orders, product INTEGER NOT NULL REFERENCES products,
 name TEXT NOT NULL, qty INTEGER NOT NULL CHECK(qty BETWEEN 1 AND 100000),
 price INTEGER NOT NULL CHECK(price>=0), PRIMARY KEY(order_id,product)
);
CREATE TABLE fulfilments (
 id INTEGER PRIMARY KEY, order_id INTEGER NOT NULL, product INTEGER NOT NULL,
 qty INTEGER NOT NULL CHECK(qty>0), fulfilled_on TEXT NOT NULL,
 FOREIGN KEY(order_id,product) REFERENCES order_items(order_id,product)
);
CREATE TABLE payments (
 id INTEGER PRIMARY KEY, request TEXT NOT NULL UNIQUE, reseller INTEGER NOT NULL REFERENCES resellers,
 paid_on TEXT NOT NULL, method TEXT NOT NULL CHECK(method IN ('Cash','Revolut','Other')),
 amount INTEGER NOT NULL CHECK(amount<>0), note TEXT NOT NULL
);
CREATE TABLE payment_allocations (
 payment INTEGER NOT NULL REFERENCES payments, order_id INTEGER NOT NULL REFERENCES orders,
 amount INTEGER NOT NULL CHECK(amount<>0), PRIMARY KEY(payment,order_id)
);
CREATE TABLE expenses (
 id INTEGER PRIMARY KEY, category TEXT NOT NULL CHECK(category IN ('Filament','Printers','Parts','Electricity','Packaging','Delivery','Other')),
 supplier TEXT NOT NULL, spent_on TEXT NOT NULL, cents INTEGER NOT NULL CHECK(cents>0),
 quantity INTEGER NOT NULL CHECK(quantity>0), method TEXT NOT NULL CHECK(method IN ('Cash','Revolut','Other')),
 receipt INTEGER REFERENCES attachments
);
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE audit (
 id INTEGER PRIMARY KEY, action TEXT NOT NULL, entity INTEGER NOT NULL,
 details TEXT NOT NULL, recorded_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE VIEW order_balances AS
SELECT o.*, r.business, r.method,
 (SELECT SUM(i.qty*i.price) FROM order_items i WHERE i.order_id=o.id) AS total,
 COALESCE((SELECT SUM(a.amount) FROM payment_allocations a WHERE a.order_id=o.id),0) AS paid
FROM orders o JOIN resellers r ON r.id=o.reseller;
