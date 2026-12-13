import assert from 'node:assert/strict';
import test from 'node:test';
import { parseGeeetechOrder } from './geeetech.ts';
import { readSlicedFile, readSlicedFilament, readSlicedPlate, readSlicedSeconds, printElectricity } from './sliced-file.ts';
import { strToU8, zipSync } from 'fflate';
import { previewUnitCost, cents, filamentRates, groupFilament, parseSupplierOrder } from './types.ts';

test('print time uses total plate duration and electricity is divided by items', async () => {
  const file=new File(['; model printing time: 4h 33m 42s; total estimated time: 4h 34m\n'], 'plate.gcode');
  assert.deepEqual(await readSlicedPlate(file),{seconds:16440,slots:[]});
  assert.equal(readSlicedSeconds('; estimated printing time (normal mode) = 1d 2h 3m 4s'),93784);
  assert.equal(readSlicedSeconds('; estimated printing time = unavailable'),null);
  const estimate=printElectricity(28800,100,0.3022,2);
  assert.equal(estimate.kWh,0.8);
  assert.equal(Math.round(estimate.plateCents),24);
  assert.equal(Math.round(estimate.itemCents),12);
});

test('sliced plate metadata preserves slot alignment and decimal grams', () => {
  const slots=readSlicedFilament('; total filament used [g] = 118.65\n; filament used [g] = 66.31, 0, 52.34\n; filament_type = PETG;PLA;PETG\n; filament_colour = #EFE4BF;#FFFFFF;#008800');
  assert.deepEqual(slots,[
    {slot:1,grams:66.31,material:'PETG',swatch:'#EFE4BF'},
    {slot:3,grams:52.34,material:'PETG',swatch:'#008800'},
  ]);
  assert.throws(()=>readSlicedFilament('; total filament used [g] = 118.65'));
});

test('3MF imports distinguish unsliced projects and let users choose a sliced plate', async () => {
  const plate = strToU8('; filament used [g] = 9.02\n; filament_type = PLA');
  const archive = (entries) => new File([zipSync(entries)],'test.gcode.3mf');
  assert.equal((await readSlicedFile(archive({'Metadata/plate_1.gcode':plate})))[0].grams,9.02);
  await assert.rejects(readSlicedFile(archive({'3D/3dmodel.model':strToU8('model')})),/no sliced G-code/i);
  const multi=archive({'Metadata/plate_1.gcode':plate,'Metadata/plate_2.gcode':strToU8('; filament used [g] = 18.5')});
  await assert.rejects(readSlicedPlate(multi),err=>{
    assert.deepEqual(err.plates,['Metadata/plate_1.gcode','Metadata/plate_2.gcode']);
    return true;
  });
  assert.equal((await readSlicedPlate(multi,'Metadata/plate_2.gcode')).slots[0].grams,18.5);
});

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

test('a pasted Geeetech order preserves colours, photos and the exact paid total', () => {
  const paste = `
[GEEETECH PETG Metal 3D Printer Filament 1.75mm, 1kg Spool](https://www.geeetech.com/products/green)
[**Quantity2**](https://www.geeetech.com/products/green)
&#x20;([image](https://cdn.shopify.com/green.jpg?v=1))
GEEETECH PETG Metal 3D Printer Filament 1.75mm, 1kg Spool
Green / EU€10.95/ea
€21.90
[GEEETECH PETG 3D Printer Filament 1.75mm, 1kg Spool](https://www.geeetech.com/products/pink)
[**Quantity1**](https://www.geeetech.com/products/pink)
&#x20;([image](https://cdn.shopify.com/pink.jpg?v=2))
GEEETECH PETG 3D Printer Filament 1.75mm, 1kg Spool
Pink / EU
€9.95
### Order totals
Item
Value
Subtotal · 3 items
€31.85
Shipping
€10.95
**Total**
EU&#x52;**€42.80**
`;
  const order = parseGeeetechOrder(paste);
  assert.equal(order.total, 4280);
  assert.deepEqual(order.lines.map(x=>[x.material,x.colour,x.quantity,x.spool_grams,x.cents,x.image]), [
    ['PETG','Green',2,1000,2943,'https://cdn.shopify.com/green.jpg?v=1'],
    ['PETG','Pink',1,1000,1337,'https://cdn.shopify.com/pink.jpg?v=2'],
  ]);
  assert.equal(parseGeeetechOrder(paste.replace('42.80','42.79')),null);
  assert.equal(parseGeeetechOrder(paste.replace('Quantity2','Quantity1')),null);
  const plain = paste.replace(/^\[GEEETECH[^\n]*\n/gm,'')
    .replace(/^\[\*\*(Quantity\d+)\*\*\][^\n]*/gm,'$1')
    .replace(/^&#x20;[^\n]*\n/gm,'');
  assert.deepEqual(parseGeeetechOrder(plain).lines.map(x=>[x.colour,x.quantity,x.image]),[
    ['Green',2,null],['Pink',1,null],
  ]);
});

test('unsliced projects expose colours without inventing weights',async()=>{
  const profile={filament_type:['PETG','PETG','PETG'],filament_colour:['#FEE5A5','#000000','#2D9E59']};
  const file=new File([zipSync({'Metadata/project_settings.config':strToU8(JSON.stringify(profile))})],'project.3mf');
  const plate=await readSlicedPlate(file);
  assert.equal(plate.manual,true);
  assert.deepEqual(plate.slots.map(s=>s.swatch),profile.filament_colour);
  await assert.rejects(readSlicedFile(file),/no per-slot/);
});

test('Snapmaker plate preserves rounded colour weights and time',async()=>{
  const gcode='; filament used [g] = 4.24, 42.87, 85.60\n; total filament used [g] = 132.70\n; estimated printing time (normal mode) = 4h 50m 50s';
  const file=new File([zipSync({'Metadata/plate_1.gcode':strToU8(gcode)})],'plate.gcode.3mf');
  const plate=await readSlicedPlate(file);
  assert.deepEqual(plate.slots.map(s=>s.grams),[4.24,42.87,85.6]);
  assert.equal(plate.seconds,17450);
});

test('convert volume or length only with known material parameters',()=>{
  assert.equal(readSlicedFilament('; filament used [cm3] = 0,10\n; filament_density = 1,1.25')[0].grams,12.5);
  assert.equal(readSlicedFilament('; filament used [mm] = 1000\n; filament_density = 1.25\n; filament_diameter = 1.75')[0].grams,3.0066);
  assert.throws(()=>readSlicedFilament('; filament used [mm] = 1000'));
});

test('live labour entry updates unit cost and profit without inventing missing costs',()=>{
  const quote=(labour)=>previewUnitCost(200,6.044,15,'0.10',labour,'7.00');
  assert.equal(quote('').total,231);
  const updated=quote('1,50');
  assert.equal(updated.total,381);
  assert.equal(updated.profit,319);
  assert.equal(updated.margin.toFixed(1),'45.6');
  assert.equal(quote('0.001'),null);
  assert.equal(previewUnitCost(null,6,15,'','1','7').total,null);
  assert.equal(previewUnitCost(200,6,15,'','1','0').margin,null);
});
