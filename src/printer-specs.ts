const snapmakerU1 = {
  model: 'Snapmaker U1',
  source: 'https://eu.snapmaker.com/products/snapmaker-u1-3d-printer',
  buildVolume: '270 × 270 × 270',
  dimensions: '584 × 499 × 730 mm',
  weight: '18.2 kg',
  toolheads: 4,
  nozzle: '0.4 mm stainless steel',
  filament: '1.75 mm',
  nozzleTemperature: '300 °C',
  bedTemperature: '100 °C',
  ratedInput: '1,150 W at 220–240 V · 400 W at 100–120 V',
};

export function printerSpecs(model: string) {
  return model.trim().replace(/\s+/g,' ').toLowerCase() === 'snapmaker u1' ? snapmakerU1 : undefined;
}

export function printerSpecsForLink(link: string) {
  try {
    const url = new URL(link);
    if (url.protocol === 'https:' &&
        ['eu.snapmaker.com','shop.snapmaker.com'].includes(url.hostname) &&
        /^\/products\/snapmaker-u1-3d-printer\/?$/.test(url.pathname)) return snapmakerU1;
  } catch {
    return undefined;
  }
}
