export function readSlicedFilament(text: string) {
  const field = (pattern: RegExp) => text.match(pattern)?.[1]?.trim();
  const weights = field(/^\s*;\s*filament used \[g\]\s*[:=]\s*([^\r\n]+)/im);
  if (!weights) throw new Error('This export has no per-slot filament weights in grams. Export a sliced plate with filament usage metadata.');
  const types = (field(/^\s*;\s*filament_type\s*[:=]\s*([^\r\n]+)/im) ?? '').split(';');
  const colours = (field(/^\s*;\s*filament_colou?r\s*[:=]\s*([^\r\n]+)/im) ?? '').split(';');
  const slots = weights.split(/[,;]/).map((part, index) => {
    const value = part.trim();
    if (!/^\d+(?:\.\d+)?$/.test(value) || Number(value) > 100_000) {
      throw new Error('The filament weights in this export could not be read safely.');
    }
    const swatch = colours[index]?.trim() ?? '';
    return {
      slot:index+1, grams:Number(value),
      material:types[index]?.trim().replaceAll('"','').toUpperCase() ?? '',
      swatch:/^#[0-9a-f]{6}$/i.test(swatch) ? swatch : '',
    };
  }).filter(slot=>slot.grams>0);
  if (!slots.length || slots.length>40) throw new Error('No supported filament slots found in the sliced file.');
  return slots;
}

export function readSlicedSeconds(text: string) {
  const normal = text.match(/^\s*;\s*(?:total estimated (?:printing )?time|estimated printing time(?: \(normal mode\))?)\s*[:=]\s*([^;\r\n]+)/im)?.[1];
  const total = text.match(/;\s*total estimated (?:printing )?time\s*[:=]\s*([^;\r\n]+)/i)?.[1];
  const model = text.match(/^\s*;\s*model printing time\s*[:=]\s*([^;\r\n]+)/im)?.[1];
  const value = (total ?? normal ?? model)?.trim();
  if (!value || !/^(?:\d+\s*[dhms]\s*)+$/i.test(value)) return null;
  const units:Record<string,number>={d:86400,h:3600,m:60,s:1};
  const seconds=[...value.matchAll(/(\d+)\s*([dhms])/gi)]
    .reduce((sum,match)=>sum+Number(match[1])*units[match[2].toLowerCase()],0);
  return seconds>0 && seconds<=8640000 ? seconds : null;
}

export class SlicedPlateChoice extends Error {
  readonly plates: string[];
  constructor(plates: string[]) {
    super('Choose which sliced plate to import.');
    this.plates=plates;
  }
}

async function slicedText(file: File, plateName?: string) {
  const maxBytes=100*1024*1024;
  if(file.size>maxBytes)throw new Error('Choose a sliced file under 100 MB.');
  const name=file.name.toLowerCase();
  if(name.endsWith('.gcode')) return file.text();
  if(!name.endsWith('.3mf')) throw new Error('Choose a .gcode file or a sliced .gcode.3mf archive.');
  const {unzip}=await import('fflate');
  const bytes=new Uint8Array(await file.arrayBuffer());
  const plates:string[]=[];
  const files=await new Promise<Record<string,Uint8Array>>((resolve,reject)=>{
    unzip(bytes,{
      filter:entry=>{
        if(!/\.gcode$/i.test(entry.name))return false;
        plates.push(entry.name);
        const selected=plateName ? entry.name===plateName : plates.length===1;
        return selected&&entry.originalSize<=maxBytes;
      }
    },(error,items)=>error?reject(error):resolve(items));
  });
  if(!plates.length)throw new Error('This 3MF contains no sliced G-code. Slice the plate and export its G-code or a sliced 3MF.');
  if(!plateName&&plates.length>1)throw new SlicedPlateChoice(plates);
  if(plateName&&!plates.includes(plateName))throw new Error('That plate is unavailable. Choose the file again.');
  const [plate]=Object.values(files);
  if(!plate)throw new Error('The sliced plate exceeds the 100 MB limit.');
  return new TextDecoder().decode(plate);
}

export async function readSlicedFile(file: File) {
  return readSlicedFilament(await slicedText(file));
}

export async function readSlicedPlate(file: File, plateName?: string) {
  const text=await slicedText(file,plateName);
  const seconds=readSlicedSeconds(text);
  if(seconds && !/^\s*;\s*filament used \[g\]\s*[:=]/im.test(text))return {seconds,slots:[]};
  return {seconds,slots:readSlicedFilament(text)};
}

export function printElectricity(seconds:number, watts:number, rate:number, items:number) {
  const kWh=seconds*watts/3_600_000;
  return {kWh,plateCents:kWh*rate*100,itemCents:kWh*rate*100/items};
}

export function printDuration(seconds:number) {
  const hours=Math.floor(seconds/3600);
  const minutes=Math.floor((seconds%3600)/60);
  const tail=seconds%60;
  return [hours?hours+' h':'',minutes?minutes+' min':'',tail?tail+' s':''].filter(Boolean).join(' ');
}
