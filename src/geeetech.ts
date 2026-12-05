import { cents } from './types.ts';

export function geeetechClipboardHtml(html: string) {
  const template = document.createElement('template');
  template.innerHTML = html.slice(0, 250000);
  const blockTags = new Set(['ARTICLE','DIV','P','LI','TR','TD','TH','SECTION','H1','H2','H3','H4','H5','H6']);
  function read(node: Node): string {
    if (node.nodeType === Node.TEXT_NODE) return node.textContent ?? '';
    if (!(node instanceof Element)) return '';
    if (node.tagName === 'BR') return '\n';
    if (node.tagName === 'SCRIPT' || node.tagName === 'STYLE') return '';
    if (node.tagName === 'IMG') {
      const source = (node.getAttribute('src') ?? '').replace(/^\/\//, 'https://');
      return source.startsWith('https://cdn.shopify.com/') ? '\n[image]('+source+')\n' : '';
    }
    const body = Array.from(node.childNodes, read).join('');
    if (node.tagName === 'A') {
      const url = node.getAttribute('href') ?? '';
      const label = body.replace(/\s+/g,' ').trim();
      if (/^https:\/\/(?:www\.)?geeetech\.com\/products\//i.test(url) &&
          (/^geeetech\b/i.test(label) || /^quantity\s*\d+$/i.test(label))) {
        return '\n['+label+']('+url+')\n';
      }
    }
    return blockTags.has(node.tagName) ? '\n'+body+'\n' : body;
  }
  return Array.from(template.content.childNodes, read).join('');
}

export function parseGeeetechOrder(source: string) {
  const text = source.slice(0, 40000)
    .replace(/&#x([\da-f]+);/gi, (entity, hex: string) => {
      const code = Number.parseInt(hex, 16);
      return code <= 0x10ffff ? String.fromCodePoint(code) : entity;
    })
    .replace(/\\&/g, '&')
    .replaceAll('*', '');
  const totalsAt = text.search(/^\s*#{0,6}\s*Order totals\s*$/im);
  if (totalsAt < 0) return null;
  const items = text.slice(0, totalsAt);
  const totals = text.slice(totalsAt);
  const titles = [...items.matchAll(/^\s*\[([^\]\r\n]*Geeetech[^\]\r\n]*)\]\((https:\/\/(?:www\.)?geeetech\.com\/products\/[^\s)]+)\)/gim)];
  const markers = titles.length ? titles : [...items.matchAll(/^\s*Quantity\s*\d+[ \t]*$/gim)];
  if (!markers.length || markers.length > 100) return null;
  const price = (value: string) => cents(value.replace(/,(?=\d{3}\.)/g, ''));
  const eur = '€\\s*([0-9][0-9.,]*)';
  const amountAfter = (label: string) => {
    const raw = totals.match(new RegExp('^\\s*' + label + '[ \\t]*:?\\s*(?:EUR\\s*)?' + eur, 'im'))?.[1];
    return raw ? price(raw) : null;
  };
  try {
    const lines = markers.map((marker, i) => {
      const block = items.slice(marker.index!, markers[i+1]?.index ?? items.length);
      const title = titles.length ? marker[1] : block.match(/^[ \t]*(Geeetech[^\r\n]*)/im)?.[1];
      const quantity = Number(block.match(/\bQuantity\s*(\d+)\b/i)?.[1]);
      const weight = title?.match(/\b(\d+(?:[.,]\d+)?)\s*(kg|g)\b/i);
      const spool_grams = weight ? Number(weight[1].replace(',', '.')) * (weight[2].toLowerCase() === 'kg' ? 1000 : 1) : 0;
      const material = title?.match(/\b(PETG|PLA|ABS|ASA|TPU|PCTG|PA)\b/i)?.[1].toUpperCase();
      const colour = block.match(/^\s*([^/\r\n\[\]]{1,100}?)\s*\/\s*EU(?=\s|€|$)/im)?.[1].trim();
      const amount = block.match(new RegExp('^[ \\t]*'+eur+'[ \\t]*$', 'm'))?.[1];
      if (!Number.isSafeInteger(quantity) || quantity < 1 || quantity > 10000 ||
          !Number.isSafeInteger(spool_grams) || spool_grams < 1 || !title || !material || !colour || !amount) {
        throw new Error('Unrecognised filament line');
      }
      const image = block.match(/\[image\]\((https:\/\/cdn\.shopify\.com\/[^\s)]+)\)/i)?.[1] ?? null;
      return { title, quantity, spool_grams, material, colour, image, merchandise:price(amount) };
    });
    const subtotal = lines.reduce((sum, line) => sum + line.merchandise, 0);
    const printedSubtotal = amountAfter('Subtotal[^\\r\\n]*');
    const shipping = amountAfter('Shipping');
    const total = amountAfter('Total');
    const printedQuantity = totals.match(/Subtotal[^\r\n]*?\b(\d+)\s+items?\b/i)?.[1];
    if (!subtotal || lines.some(line=>line.merchandise<=0) || printedSubtotal !== subtotal || total === null || total > 100000000 || shipping === null ||
        subtotal + shipping !== total || (printedQuantity && +printedQuantity !== lines.reduce((sum, line)=>sum+line.quantity,0))) return null;
    let running = 0;
    let allocated = 0;
    const costed = lines.map(line => {
      running += line.merchandise;
      const share = Math.round(running * total / subtotal);
      const cents = share - allocated;
      allocated = share;
      return { ...line, cents };
    });
    return { subtotal, shipping, total, lines:costed };
  } catch {
    return null;
  }
}
