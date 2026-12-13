function colour(value:string) {
  const clean=value.trim().replaceAll('"','');
  return /^#[0-9a-f]{6}(?:[0-9a-f]{2})?$/i.test(clean)?clean:'';
}

function convertedWeights(text:string) {
  const usage=text.match(/^\s*;\s*filament used \[(mm|cm3|cm³)\]\s*[:=]\s*([^\r\n]+)/im);
  if(!usage)return;
  const densities=text.match(/^\s*;\s*filament_density\s*[:=]\s*([^\r\n]+)/im)?.[1].split(/[,;]/);
  const diameters=text.match(/^\s*;\s*filament_diameter\s*[:=]\s*([^\r\n]+)/im)?.[1].split(/[,;]/);
  return usage[2].split(/[,;]/).map((part,i)=>{
    const amount=Number(part);
    if(!part.trim()||!Number.isFinite(amount)||amount<0)throw new Error('Invalid filament usage.');
    if(!amount)return '0';
    const density=Number(densities?.[i]);
    const diameter=Number(diameters?.[i]);
    const length=usage[1].toLowerCase()==='mm';
    if(!(density>0&&density<=25)||(length&&!(diameter>0&&diameter<=5)))
      throw new Error('Export sliced weights in grams or include filament density and diameter for each used slot.');
    const volume=length?amount*Math.PI*(diameter/2)**2/1000:amount;
    return (volume*density).toFixed(4);
  }).join(',');
}

export function readSlicedFilament(text: string) {
  const field = (pattern: RegExp) => text.match(pattern)?.[1]?.trim();
  const weights = field(/^\s*;\s*filament used \[g\]\s*[:=]\s*([^\r\n]+)/im)??convertedWeights(text);
  if (!weights) throw new Error('This export has no per-slot filament weights in grams. Export a sliced plate with filament usage metadata.');
  const types = (field(/^\s*;\s*filament_type\s*[:=]\s*([^\r\n]+)/im) ?? '').split(/[,;]/);
  const colours = (field(/^\s*;\s*filament_colou?r\s*[:=]\s*([^\r\n]+)/im) ?? '').split(/[,;]/);
  const slots = weights.split(/[,;]/).map((part, index) => {
    const value = part.trim();
    if (!/^\d+(?:\.\d+)?$/.test(value) || Number(value) > 100_000) {
      throw new Error('The filament weights in this export could not be read safely.');
    }
    const swatch = colours[index]?.trim() ?? '';
    return {
      slot:index+1, grams:Number(value),
      material:types[index]?.trim().replaceAll('"','').toUpperCase() ?? '',
      swatch:colour(swatch),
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

type SlicedPlate = {manual?:boolean;bedWarning?:boolean;seconds:number|null; slots:ReturnType<typeof readSlicedFilament>};

function readPlateMetadata(xml:string) {
  const plates=new Map<string,SlicedPlate>();
  if(/<!DOCTYPE/i.test(xml))return plates;
  const document=new DOMParser().parseFromString(xml,'application/xml');
  if(document.querySelector('parsererror')||document.documentElement.tagName!=='config')return plates;
  for(const plate of Array.from(document.documentElement.children).filter(node=>node.tagName==='plate')){
    const children=Array.from(plate.children);
    const field=(key:string)=>children.find(node=>node.tagName==='metadata'&&node.getAttribute('key')===key)?.getAttribute('value');
    const index=Number(field('index')??field('plater_id'));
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
      const swatch=entry.getAttribute('color')??entry.getAttribute('colour')??'';
      slots.push({slot,grams,material:(entry.getAttribute('type')??'').trim().toUpperCase(),
        swatch:colour(swatch)});
    }
    if(!valid)slots.length=0;
    const bedWarning=children.some(node=>node.tagName==='warning'&&node.getAttribute('msg')==='bed_temperature_too_high_than_filament');
    if(seconds||slots.length)plates.set('Plate '+index,{seconds,slots,...(bedWarning?{bedWarning}: {})});
  }
  return plates;
}

const maxFileBytes=100*1024*1024;
const maxMetadataBytes=1024*1024;
const profilePath='metadata/project_settings.config';
function settings(bytes?:Uint8Array){
  if(!bytes)return '';
  try{
    const json=JSON.parse(new TextDecoder().decode(bytes));
    return ['filament_type','filament_colour','filament_density','filament_diameter'].map(key=>{
      const list=json?.[key];
      if(!Array.isArray(list)||list.length>40)return '';
      const values=list.map(v=>typeof v==='string'||typeof v==='number'?String(v).replace(/[\r\n;,]/g,''):'');
      return values.some(Boolean)?'\n; '+key+' = '+values.join(';'):'';
    }).join('');
  }catch{return '';}
}
const metadataPath='metadata/slice_info.config';

function readGcode(text:string, metadata?:SlicedPlate):SlicedPlate {
  const seconds=readSlicedSeconds(text)??metadata?.seconds??null;
  const hasWeights=/^\s*;\s*filament used \[g\]\s*[:=]/im.test(text);
  if(!hasWeights){
    if(metadata?.slots.length)return {seconds,slots:metadata.slots};
    if(seconds&&!/filament used \[(mm|cm3|cm³)\]/i.test(text))return {seconds,slots:[]};
  }
  const slots=readSlicedFilament(text);
  for(const slot of slots){
    const info=metadata?.slots.find(item=>item.slot===slot.slot);
    slot.material ||= info?.material??'';
    slot.swatch ||= info?.swatch??'';
  }
  return {seconds,slots};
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
        if([metadataPath,profilePath].includes(entry.name.toLowerCase()))return entry.originalSize<=maxMetadataBytes;
        if(!/\.gcode$/i.test(entry.name))return false;
        gcodeNames.push(entry.name);
        const selected=plateName?entry.name===plateName:gcodeNames.length===1;
        return selected&&entry.originalSize<=maxFileBytes;
      }
    },(error,items)=>error?reject(error):resolve(items));
  });
  const decoder=new TextDecoder();
  const profile=settings(Object.entries(files).find(([name])=>name.toLowerCase()===profilePath)?.[1]);
  const metadataEntry=Object.entries(files).find(([name])=>name.toLowerCase()===metadataPath);
  const metadata=metadataEntry?readPlateMetadata(decoder.decode(metadataEntry[1])):new Map<string,SlicedPlate>();
  const metadataName=(name:string)=>'Plate '+(name.match(/(?:^|\/)plate_(\d+)\.gcode$/i)?.[1]??'');
  const linked=new Set(gcodeNames.map(metadataName));
  const names=[...gcodeNames,...[...metadata.keys()].filter(name=>!linked.has(name))];
  if(!names.length&&profile){
    const types=profile.match(/; filament_type = (.+)/)?.[1].split(';')??[];
    const colours=profile.match(/; filament_colour = (.+)/)?.[1].split(';')??[];
    const count=Math.max(types.length,colours.length);
    if(count)return {manual:true,seconds:null,slots:Array.from({length:count},(_,i)=>({
      slot:i+1,grams:0,material:types[i]?.trim().toUpperCase()??'',swatch:colour(colours[i]??'')
    }))};
  }
  if(!names.length)throw new Error('This 3MF contains no sliced G-code or readable usage estimates. Slice the plate and export a sliced 3MF or its G-code.');
  if(!plateName&&names.length>1)throw new SlicedPlateChoice(names);
  const selected=plateName??names[0];
  if(!names.includes(selected))throw new Error('That plate is unavailable. Choose the file again.');
  const plateInfo=metadata.get(selected)??metadata.get(metadataName(selected));
  const gcode=files[selected];
  if(gcode){
    const result=readGcode(decoder.decode(gcode)+profile,plateInfo);
    if(plateInfo?.bedWarning)result.bedWarning=true;
    return result;
  }
  if(plateInfo)return plateInfo;
  throw new Error('The sliced plate exceeds the 100 MB limit.');
}

export async function readSlicedFile(file:File) {
  const plate=await readSlicedPlate(file);
  if(plate.manual||!plate.slots.length)throw new Error('This export has no per-slot filament weights in grams.');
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
