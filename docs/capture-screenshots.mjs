import { chromium } from 'playwright';
import { mkdir } from 'node:fs/promises';

const date = new Intl.DateTimeFormat('sv-SE', { timeZone: 'Europe/Dublin' }).format(new Date());
const product = { id: 1, name: 'Telefon Savings Box', price: 700, photo: null, archived: 0 };
const sportProduct = { ...product, id: 2, name: 'Telefon Savings Box Sports Variation' };
const buyer = { id: 1, business: 'Sample Stationery', person: 'Alex', method: 'Cash', archived: 0 };
const item = { product: 1, name: product.name, qty: 6, price: 700, fulfilled: 0 };
const openOrder = { id: 12, reseller: 1, business: buyer.business, method: 'Cash', ordered_on: date, sold_on: null, status: 'Printing', notes: '', total: 4200, paid: 0, items: [item] };
const lots = [
  { expense_id: 1, supplier: 'Sample Filament Co.', material: 'PETG', colour: 'Cream', spent_on: date, quantity: 2, spool_grams: 1000, cents: 2546, bought_grams: 2000, remaining_grams: 2000, manual_used_grams: 0 },
  { expense_id: 2, supplier: 'Sample Filament Co.', material: 'PETG', colour: 'Green', spent_on: date, quantity: 2, spool_grams: 1000, cents: 2400, bought_grams: 2000, remaining_grams: 1000, manual_used_grams: 1000 },
  { expense_id: 3, supplier: 'Sample Filament Co.', material: 'PLA', colour: 'Black', spent_on: date, quantity: 1, spool_grams: 1000, cents: 1400, bought_grams: 1000, remaining_grams: 180, manual_used_grams: 820 },
];
const ledger = {
  resellers: [buyer],
  products: [product, sportProduct],
  assignments: [product, sportProduct].map(({ id }) => ({ reseller: 1, product: id, price: null })),
  orders: [openOrder, { ...openOrder, id: 11, sold_on: date, status: 'Fulfilled', paid: 4200, items: [{ ...item, fulfilled: 6 }] }],
  payments: [{ id: 1, reseller: 1, paid_on: date, method: 'Cash', amount: 4200, note: '', lines: [{ order_id: 11, amount: 4200 }] }],
  expenses: lots.map(lot => ({ id: lot.expense_id, category: 'Filament', ...lot })),
  supplier_orders: [],
  filament: lots,
  filament_events: [],
  filament_recipes: [],
  printers: [],
  settings: {},
};

const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1160, height: 780 } });
  await page.addInitScript((fixture) => {
    window.__TAURI_INTERNALS__ = {
      invoke: async (command) => {
        if (command === 'read_ledger') return fixture;
        throw new Error('Unexpected screenshot command: ' + command);
      },
    };
  }, ledger);
  await page.goto('http://127.0.0.1:1420', { waitUntil: 'networkidle' });
  await page.getByRole('heading', { name: 'Orders', exact: true }).waitFor();
  await page.getByRole('navigation').getByRole('button', { name: 'Overview' }).click();
  await page.getByRole('heading', { name: 'Production queue' }).waitFor();
  await mkdir('screenshots', { recursive: true });
  await page.screenshot({ path: 'screenshots/workshop-overview.png', animations: 'disabled' });

  await page.getByRole('navigation').getByRole('button', { name: 'Filament' }).click();
  await page.getByRole('heading', { name: 'PETG / Green' }).waitFor();
  await page.getByText('Purchases and activity (1)', { exact: true }).nth(1).click();
  await page.screenshot({ path: 'screenshots/filament-stock.png', animations: 'disabled' });
  await page.getByRole('navigation').getByRole('button', { name: 'Orders' }).click();
  await page.setViewportSize({ width: 1160, height: 1100 });
  await page.getByRole('button', { name: 'New order' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByText(/^Football teams/).click();
  await dialog.getByRole('spinbutton', { name: /^Liverpool/ }).fill('2');
  await dialog.getByRole('spinbutton', { name: /^Manchester United/ }).fill('3');
  await dialog.getByText('€35.00', { exact: true }).waitFor();
  await dialog.screenshot({ path: 'screenshots/football-order.png', animations: 'disabled' });

  const cover = await browser.newPage({ viewport: { width: 1200, height: 460 } });
  await cover.setContent(`<!doctype html><html lang="en"><meta charset="utf-8">
  <style>
    * { box-sizing: border-box; }
    body { margin: 0; color: #e8f4f4; font-family: system-ui,sans-serif; background: #101f30; }
    main {
      min-height: 460px; position: relative; display: flex; align-items: center; padding: 70px;
      background-image: linear-gradient(#6abec820 1px, transparent 1px),
        linear-gradient(90deg, #6abec820 1px, transparent 1px), radial-gradient(ellipse at 85% 50%, #1b4551, #101f30 66%);
      background-size: 32px 32px, 32px 32px, auto;
    }
    h1 { font-size: 75px; letter-spacing: -.06em; margin: 10px 0 15px; }
    p { margin: 0; font-size: 24px; color: #b6d2d7; }
    .label { font: 600 16px ui-monospace,monospace; color: #84ecd1; letter-spacing: .13em; }
    .diagram { width: 340px; height: 315px; margin-left: auto; position: relative; }
    .frame { position: absolute; inset: 20px 24px 65px; border: 2px solid #78d3c4; border-bottom: 0; }
    .rail { position: absolute; top: 105px; left: 24px; right: 24px; border-top: 2px solid #78d3c4; }
    .head { position: absolute; top: 83px; left: 148px; width: 44px; height: 44px; border: 2px solid #c1e8e3; background: #254c5e; }
    .head::after { content: ''; position: absolute; top: 42px; left: 11px; border: 9px solid transparent; border-top-color: #c1e8e3; }
    .layers { position: absolute; left: 111px; right: 103px; bottom: 66px; height: 77px;
      border-radius: 9px 9px 0 0; border: 1px solid #9af4de;
      background: repeating-linear-gradient(#7fe7cf 0 3px,#368f8c 3px 6px); }
    .bed { position: absolute; bottom: 55px; left: 9px; right: 9px; height: 12px; border: 1px solid #8cc8d0; background: #294b60; }
    .dimension { position: absolute; bottom: 22px; left: 9px; right: 9px; border-block-end: 1px dashed #8cc8d0; text-align:center; }
    .dimension span { color: #c1e8e3; font: 13px ui-monospace,monospace; background: #193744; padding: 4px 10px; }
  </style>
  <main><div><div class="label">WORKSHOP LEDGER</div><h1>3DPrint Ledger</h1>
  <p>Orders, filament and costs for your print workshop.</p></div>
  <div class="diagram" aria-hidden="true"><div class="frame"></div><div class="rail"></div><div class="head"></div>
  <div class="layers"></div><div class="bed"></div><div class="dimension"><span>FDM PRINT BED</span></div></div></main></html>`);
  await cover.screenshot({ path: 'screenshots/release-cover.png', animations: 'disabled' });
} finally {
  await browser.close();
}
