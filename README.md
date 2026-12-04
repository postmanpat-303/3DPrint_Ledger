# 3DPrint Ledger

Offline Windows bookkeeping for a small 3D-printing workshop. The first test version opens an empty ledger.

## Run on Windows

Install Node.js 22 or newer, stable Rust with the MSVC toolchain, Visual Studio Build Tools with **Desktop development with C++**, and Microsoft Edge WebView2 Runtime.

```powershell
npm install
npm run tauri dev
```

Local checks and a standalone executable:

```powershell
npm run check
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --no-bundle
```

The executable is written to `src-tauri/target/release/ledger.exe`. WebView2 must be installed on the test PC.

## First local test

1. Add two products and photos, then create a reseller and assign both products. Leave a reseller price blank to use the catalogue price.
2. Place an order from the reseller card. Enter quantities, save, then restart the app. Place another order using **Repeat last order**.
3. Open an order and choose **Mark as sold**. Confirm the preselected receipt and verify the balance is zero. On another order untick **Payment received** and verify the balance remains outstanding.
4. Use **Record payment** for a partial receipt or a receipt split across orders from the same reseller. For a receipt correction, reverse the affected allocation with a reason and enter the corrected receipt. The original and reversal remain in history.
5. Record an expense with a receipt and check the monthly totals and CSV exports. CSV monetary columns use integer euro cents.
6. In Settings, save an existing local or NAS folder and choose **Back up now**. Restore a backup only into a ledger you are ready to replace. Disconnect the NAS and check that local entry still works.

## Filament purchases

In Expenses, choose Filament and select Amazon.ie, Geeetech or AliExpress, or enter another supplier. The same supplier shortcuts and order linking work for every expense category. Enter the final total paid after delivery, VAT and discounts. Add the roll count, material and colour, and check the weight per roll. New entries start at 1,000 g per roll. The form calculates the cost per roll and per kilo and records the grand total once. Use one entry per group of identical rolls. Older expenses can be edited to add their roll weight. Expand **Link a supplier order**, paste the order summary and tick the detected final total to link it. Review the amount and roll count before saving. The app keeps the order number and final amount, and catches duplicate links when a supplier order number is present. Order summaries are entered by copy and paste.

## Estimated filament stock

The product recipe editor can read a local .gcode file or a sliced .gcode.3mf archive. If an archive includes multiple sliced plates, choose the one to read. A project .3mf without embedded G-code needs to be sliced and exported first. The importer reads available print time and per-slot gram estimates. Enter the number of identical items on the plate and map each slot to an inventory colour before saving the recipe. A separate base needs a separate measurement if it was sliced on another plate.

In **Products**, edit a product and add a filament recipe with decimal grams per item. PETG and PLA recipes are configured separately. The Telefon example includes the slicer's tower totals. Confirm the slot colours against your stock names and add the separate black base once weighed. On **Mark as sold**, choose the material actually used or let the app select a complete recipe from stock. Each order line uses one material, drawing from oldest matching lots first and continuing onto the next lot as needed. Insufficient stock keeps the sale open. Sales already marked sold are unaffected. Automatic usage appears in stock history with the sale number.

Use **Import Geeetech order** in Expenses or Filament to paste a complete order. Review the parsed colours, quantities and final EUR total, fill in the purchase date, and save. The import records one supplier order and allocates its shipping across filament lines in proportion to their merchandise cost, rounded to the cent. Each line adds a purchase lot to the matching material and colour group. Available Shopify photo links are kept with the lots and display when online.

Filament expenses with a roll weight appear in **Filament**. Purchases add their roll count multiplied by the net filament weight per roll. Log whole grams used for prints or lost as waste, and use **Return** with a reason when correcting an earlier deduction. These movements change estimated stock without adding expenses. Use **Buy again** to start a new expense with the supplier, roll count, material, colour and roll weight from the latest visible purchase. Enter the new final total and save when ready. Retain the purchase if it has activity. Add a weight to an older filament expense to start tracking that purchase.

## Workshop printers

Use **Add my five printers** to create separate profiles for the two Snapmaker U1s, Bambu Lab P2S and A1 mini, and Anycubic Kobra X. Paste a supported manufacturer's HTTPS product page into a printer and choose **Get name and photo** to preview its metadata. Saved photos are available offline. You can also enter details and attach a photo manually. Average power is a measured value you enter.

## Storage and scope

- The live SQLite database lives under the current user's local application data. The SQLite online backup API produces a versioned, self-contained `.ledger` file. It is checked locally and again on the destination before being renamed into place. A daily backup is attempted while the app runs and failures retry at the next 15-minute check. The newest 14 scheduled or manual backups are retained.
- Phase 1 stores photos and expense receipts as managed SQLite attachments. This differs from the brief's relative file paths and multi-file archive. A single consistent snapshot therefore contains the records, receipts, photos and backup configuration. Appearance is a per-PC setting in WebView storage. Restore checks integrity and the schema version, and keeps a local pre-restore safety copy.
- Resellers and products are archived. Payments are append-only and corrections use a signed reversal. Separate sale and fulfilment dates are stored. Repeat entry uses current agreed prices and the prior quantities. Direct sale saves the order before asking for sale confirmation, so cancelling that confirmation leaves an open order.
- Printer profiles, per-print costing, estimated margins and production estimates are planned work. XLSX/PDF reports and invoice workflows are later work. Phase 1 has no draft autosave, generic undo or duplicate detection across independently entered orders. Automatic retries of the same order/payment request and repeated sale confirmation are idempotent.
- NAS destinations are entered as paths. Backups and receipts contain business data. Keep them on storage with appropriate access permissions.
