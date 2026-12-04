import assert from 'node:assert/strict';
import test from 'node:test';
import { cents, filamentRates, parseSupplierOrder } from './types.ts';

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
