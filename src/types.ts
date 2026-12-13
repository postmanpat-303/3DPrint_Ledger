
export type Method = 'Cash'|'Revolut'|'Other';
export type Reseller = {id:number; person:string; business:string; address:string; phone:string; email:string; notes:string; method:Method; archived:number};
export type UnitCost = {
  id:number;filament:number|null;electricity:number|null;wear:number|null;total:number|null;
  colours:{colour:string;centigrams:number;cents:number|null}[];
};
export type Product = {packaging_cents?:number;labour_cents?:number;cost_material?:'PETG'|'PLA'|null;id:number; name:string; price:number; photo:number|null; archived:number};
export type PrintEstimate = {product_id:number; printer_id:number|null; plate_seconds:number; plate_items:number};
export type Item = {sale_cost_cents?:number|null;product:number; name:string; qty:number; price:number; fulfilled:number; teams?:Record<string,number>};
export type Order = {id:number; reseller:number; business:string; method:Method; ordered_on:string; sold_on:string|null; notes:string; status:string; total:number; paid:number; items:Item[]};
export type Expense = {id:number; category:string; supplier:string; spent_on:string; cents:number; quantity:number; method:Method; receipt:number|null; material:string|null; colour:string|null; spool_grams:number|null; order_reference:string|null; order_total:number|null; supplier_order_id:number|null; stock_image:string|null; stock_photo?:number|null};
export type SupplierOrder = {id:number; supplier:string; reference:string|null; spent_on:string; subtotal:number; shipping:number; total:number};
export type Receipt = {id:number; reseller:number; paid_on:string; method:Method; amount:number; note:string; lines:{order_id:number;amount:number}[]};
export type FilamentLot = {
  expense_id:number; supplier:string; material:string|null; colour:string|null; spent_on:string;
  quantity:number; spool_grams:number; cents:number; bought_grams:number; remaining_grams:number; manual_used_grams:number; stock_retired?:number;
};
export const filamentKinds = ['Used','Waste','Return'] as const;
export type FilamentKind = typeof filamentKinds[number];
export type FilamentEvent = {id:number; expense_id:number; grams:number; kind:FilamentKind; used_on:string; note:string};
export type FilamentRecipe = {product_id:number;material:'PETG'|'PLA';colour:string;centigrams:number};
export type Printer = {id:number;name:string;model:string;printer_url:string;build_volume:string;measured_watts:number|null;purchase_cents:number|null;wear_cents:number|null;notes:string;photo:number|null};
export type Ledger = {unit_costs?:UnitCost[];resellers:Reseller[]; products:Product[]; assignments:{reseller:number;product:number;price:number|null}[]; orders:Order[]; payments:Receipt[]; expenses:Expense[]; supplier_orders:SupplierOrder[]; filament:FilamentLot[]; filament_events:FilamentEvent[]; filament_recipes:FilamentRecipe[]; printers:Printer[]; print_estimates?:PrintEstimate[]; settings:Record<string,string>};
export type Attachment = {mime:string;data:string};
export const methods = ['Cash','Revolut','Other'] as const;
export const categories = ['Filament','Printers','Parts','Electricity','Packaging','Delivery','Other'];
export const today = () => new Intl.DateTimeFormat('sv-SE',{timeZone:'Europe/Dublin'}).format(new Date());
export const money = (c:number) => new Intl.NumberFormat('en-IE',{style:'currency',currency:'EUR'}).format(c/100);
export const euro = (c:number) => (c/100).toFixed(2);
export const date = (d:string|null) => d ? d.split('-').reverse().join('/') : '-';
export function cents(value:string) {
  const clean=value.trim().replace(',','.');
  if(!/^\d{1,7}(\.\d{1,2})?$/.test(clean)) throw new Error('Enter a euro amount with up to two decimal places.');
  const [whole,fraction='']=clean.split('.');
  return Number(whole)*100+Number(fraction.padEnd(2,'0'));
}

export function filamentRates(total:number, rolls:number|undefined, grams:number|null|undefined) {
  if (total<=0 || !rolls || !grams || !Number.isSafeInteger(rolls) || !Number.isSafeInteger(grams) || rolls<1 || grams<1) return null;
  const weight = rolls*grams;
  return {perRoll:Math.round(total/rolls),perKilo:Math.round(total*1000/weight)};
}

const wholeNumber = new Intl.NumberFormat('en-IE',{maximumFractionDigits:2});
export const filamentGrams = (grams:number) => wholeNumber.format(grams)+' g';
const stockWeight = new Intl.NumberFormat('en-IE',{maximumFractionDigits:3});
export const filamentKilograms = (grams:number) => stockWeight.format(grams/1000)+' kg';

export function groupFilament(lots:FilamentLot[]) {
  const groups = new Map<string,{material:string;colour:string;bought:number;remaining:number;lots:FilamentLot[]}>();
  for (const lot of lots) {
    const material = lot.material?.trim() || 'Unspecified material';
    const colour = lot.colour?.trim() || 'Unspecified colour';
    const key = JSON.stringify([material.toLowerCase(),colour.toLowerCase()]);
    const group = groups.get(key) ?? {material,colour,bought:0,remaining:0,lots:[]};
    group.bought += lot.bought_grams;
    group.remaining += lot.remaining_grams;
    group.lots.push(lot);
    groups.set(key,group);
  }
  return [...groups.entries()].map(([key,group])=>({
    key,...group,lots:group.lots.sort((first,second)=>second.spent_on.localeCompare(first.spent_on)||second.expense_id-first.expense_id)
  })).sort((first,second)=>first.material.localeCompare(second.material)||first.colour.localeCompare(second.colour));
}

export function parseSupplierOrder(summary:string) {
  const clean=summary.slice(0,20000).replace(/[*_\u00a0]/g,' ');
  const reference=clean.match(/^\s*(?:order\s*(?:number|no\.?|id)|order\s+#)\s*[:#]?\s*([a-z0-9][a-z0-9-]{3,99})[ \t]*$/im)?.[1];
  // Explicit paid totals take priority over generic order totals.
  for (const label of [/grand total/i, /total paid|amount paid/i, /order total/i]) {
    if (label.source==='order total' && /promotion applied|discount applied/i.test(clean)) continue;
    const row=new RegExp('^\\s*(?:'+label.source+')\\s*:?\\s*(?:EUR\\s*|\\u20ac\\s*)?([0-9][0-9.,]*)\\s*(?:EUR)?[ \\t]*$','im');
    const raw=clean.match(row)?.[1];
    if (!raw) continue;
    const value=raw.replace(/,(?=\d{3}(?:[.,]|$))/g,'');
    if (!/^\d+[.,]\d{2}$/.test(value)) continue;
    try {
      const total=cents(value);
      if (total>0 && total<=100000000) return {total,reference};
    } catch { continue; }
  }
  return null;
}

export function previewUnitCost(filament:number|null, electricity:number|null, wear:number,
  packaging:string, labour:string, price:string) {
  try {
    const extras=(packaging.trim()?cents(packaging):0)+(labour.trim()?cents(labour):0);
    const total=filament===null||electricity===null?null:
      Math.round(filament)+Math.round(electricity)+Math.round(wear)+extras;
    const selling=price.trim()?cents(price):null;
    const profit=total===null||selling===null?null:selling-total;
    return {extras,total,profit,margin:profit!==null&&selling?100*profit/selling:null};
  } catch {
    return null;
  }
}
