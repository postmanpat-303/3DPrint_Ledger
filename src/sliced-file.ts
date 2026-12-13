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

type SlicedPlate = {seconds:number|null; slots:ReturnType<typeof readSlicedFilament>};

function readPlateMetadata(xml:string) {
  const plates=new Map<string,SlicedPlate>();
  if(/<!DOCTYPE/i.test(xml))return plates;
  const document=new DOMParser().parseFromString(xml,'application/xml');
  if(document.querySelector('parsererror')||document.documentElement.tagName!=='config')return plates;
  for(const plate of Array.from(document.documentElement.children).filter(node=>node.tagName==='plate')){
    const children=Array.from(plate.children);
    const field=(key:string)=>children.find(node=>node.tagName==='metadata'&&node.getAttribute('key')===key)?.getAttribute('value');
    const index=Number(field('index'));
    if(!Number.isSafeInteger(index)||index<1||plates.has('Plate '+index))continue;
    const time=Number(field('prediction'));
    const seconds=Number.isSafeInteger(time)&&time>0&&time<=8640000?time:null;
    const slots:SlicedPlate['slots']=[];
    const seen=new Set<number>();
    let valid=true;
    for(const entry of children.filter(node=>node.tagName==='filament')){
      const weight=entry.getAttribute('used_g');
      const grams=Number(weight);
      const slot=Number(entry.getAttribute('id'));
      if(weight===null||!/^(?:\d+(?:\.\d+)?|\.\d+)$/.test(weight)||grams>100000||
        !Number.isSafeInteger(slot)||slot<1||slot>40||seen.has(slot)){
        valid=false;break;
      }
      seen.add(slot);
      if(grams===0)continue;
      const swatch=entry.getAttribute('color')??'';
      slots.push({slot,grams,material:(entry.getAttribute('type')??'').trim().toUpperCase(),
        swatch:/^#[0-9a-f]{6}$/i.test(swatch)?swatch:''});
    }
    if(!valid)slots.length=0;
    if(seconds||slots.length)plates.set('Plate '+index,{seconds,slots});
  }
  return plates;
}

const maxFileBytes=100*1024*1024;
const maxMetadataBytes=1024*1024;
const metadataPath='metadata/slice_info.config';

function readGcode(text:string, metadata?:SlicedPlate):SlicedPlate {
  const seconds=readSlicedSeconds(text)??metadata?.seconds??null;
  const hasWeights=/^\s*;\s*filament used \[g\]\s*[:=]/im.test(text);
  if(!hasWeights){
    if(metadata?.slots.length)return {seconds,slots:metadata.slots};
    if(seconds)return {seconds,slots:[]};
  }
  return {seconds,slots:readSlicedFilament(text)};
}

export async function readSlicedPlate(file:File, plateName?:string):Promise<SlicedPlate> {
  if(file.size>maxFileBytes)throw new Error('Choose a sliced file under 100 MB.');
  const name=file.name.toLowerCase();
  if(name.endsWith('.gcode'))return readGcode(await file.text());
  if(!name.endsWith('.3mf'))throw new Error('Choose a .gcode file or a sliced .3mf archive.');
  const {unzip}=await import('fflate');
  const bytes=new Uint8Array(await file.arrayBuffer());
  const gcodeNames:string[]=[];
  const files=await new Promise<Record<string,Uint8Array>>((resolve,reject)=>{
    unzip(bytes,{
      filter:entry=>{
        if(entry.name.toLowerCase()===metadataPath)return entry.originalSize<=maxMetadataBytes;
        if(!/\.gcode$/i.test(entry.name))return false;
        gcodeNames.push(entry.name);
        const selected=plateName?entry.name===plateName:gcodeNames.length===1;
        return selected&&entry.originalSize<=maxFileBytes;
      }
    },(error,items)=>error?reject(error):resolve(items));
  });
  const decoder=new TextDecoder();
  const metadataEntry=Object.entries(files).find(([name])=>name.toLowerCase()===metadataPath);
  const metadata=metadataEntry?readPlateMetadata(decoder.decode(metadataEntry[1])):new Map<string,SlicedPlate>();
  const metadataName=(name:string)=>'Plate '+(name.match(/(?:^|\/)plate_(\d+)\.gcode$/i)?.[1]??'');
  const linked=new Set(gcodeNames.map(metadataName));
  const names=[...gcodeNames,...[...metadata.keys()].filter(name=>!linked.has(name))];
  if(!names.length)throw new Error('This 3MF contains no sliced G-code or readable usage estimates. Slice the plate and export a sliced 3MF or its G-code.');
  if(!plateName&&names.length>1)throw new SlicedPlateChoice(names);
  const selected=plateName??names[0];
  if(!names.includes(selected))throw new Error('That plate is unavailable. Choose the file again.');
  const plateInfo=metadata.get(selected)??metadata.get(metadataName(selected));
  const gcode=files[selected];
  if(gcode)return readGcode(decoder.decode(gcode),plateInfo);
  if(plateInfo)return plateInfo;
  throw new Error('The sliced plate exceeds the 100 MB limit.');
}

export async function readSlicedFile(file:File) {
  const plate=await readSlicedPlate(file);
  if(!plate.slots.length)throw new Error('This export has no per-slot filament weights in grams.');
  return plate.slots;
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
