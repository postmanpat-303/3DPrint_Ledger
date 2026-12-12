import { chromium } from 'playwright';
import { mkdir } from 'node:fs/promises';

const date = new Intl.DateTimeFormat('sv-SE', { timeZone: 'Europe/Dublin' }).format(new Date());
const product = { id: 1, name: 'Telefon Savings Box', price: 700, photo: null, archived: 0 };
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
  products: [product],
  assignments: [{ reseller: 1, product: 1, price: null }],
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
} finally {
  await browser.close();
}
