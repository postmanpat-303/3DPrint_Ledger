
export type Method = 'Cash'|'Revolut'|'Other';
export type Reseller = {id:number; person:string; business:string; address:string; phone:string; email:string; notes:string; method:Method; archived:number};
export type Product = {id:number; name:string; price:number; photo:number|null; archived:number};
export type Item = {product:number; name:string; qty:number; price:number; fulfilled:number};
export type Order = {id:number; reseller:number; business:string; method:Method; ordered_on:string; sold_on:string|null; status:string; total:number; paid:number; items:Item[]};
export type Expense = {id:number; category:string; supplier:string; spent_on:string; cents:number; quantity:number; method:Method; receipt:number|null};
export type Receipt = {id:number; reseller:number; paid_on:string; method:Method; amount:number; note:string; lines:{order_id:number;amount:number}[]};
export type Ledger = {resellers:Reseller[]; products:Product[]; assignments:{reseller:number;product:number;price:number|null}[]; orders:Order[]; payments:Receipt[]; expenses:Expense[]; settings:Record<string,string>};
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
