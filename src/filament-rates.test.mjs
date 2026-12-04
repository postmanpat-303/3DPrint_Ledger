import assert from 'node:assert/strict';
import test from 'node:test';
import { cents, filamentRates, groupFilament, parseSupplierOrder } from './types.ts';

test('two 1 kg rolls share the final order total', () => {
  assert.deepEqual(filamentRates(cents('25.46'), 2, 1000), { perRoll: 1273, perKilo: 1273 });
});
test('nonstandard roll sizes and half-cents round to the nearest cent', () => {
  assert.deepEqual(filamentRates(cents('25.45'), 2, 750), { perRoll: 1273, perKilo: 1697 });
  assert.equal(filamentRates(2546, 2, null), null);
  assert.equal(filamentRates(2546, 0, 1000), null);
});

test('supplier summaries prefer the grand total after the promotion', () => {
  const summary='Order number: TEST-001\nOrder Total: EUR 29.45\nPromotion Applied: -EUR 3.99\n**Grand Total:**\n**\u20ac25.46**';
  assert.deepEqual(parseSupplierOrder(summary), {total:2546, reference:'TEST-001'});
  assert.equal(parseSupplierOrder('Subtotal: EUR 20.70\nPostage: EUR 3.24'), null);
});

test('paid-total labels match whole lines', () => {
  assert.equal(parseSupplierOrder('Total Paid: EUR 25.46')?.total, 2546);
  assert.equal(parseSupplierOrder('Amount Paid: EUR 25.46')?.total, 2546);
  assert.equal(parseSupplierOrder('Previous amount paid: EUR 10.00'), null);
});

test('stock groups material and colour across purchases while retaining each lot', () => {
  const cream = {expense_id:1, supplier:'Example', material:'PETG', colour:'Cream',
    spent_on:'2026-12-01', quantity:2, spool_grams:1000, cents:2546, bought_grams:2000, remaining_grams:940};
  const later = {...cream, expense_id:2, material:'petg', colour:' cream ', spent_on:'2026-12-02',
    quantity:1, bought_grams:1000, remaining_grams:1000};
  const lots = [cream,later,{...cream,expense_id:3,material:'PLA'}];
  const groups = groupFilament(lots);
  const petg = groups.find(group=>group.material==='PETG');
  assert.equal(petg.remaining,1940);
  assert.deepEqual(petg.lots.map(lot=>lot.expense_id),[2,1]);
  assert.equal(groups.length,2);
  assert.deepEqual(lots.map(lot=>lot.expense_id),[1,2,3]);
});
