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

export async function readSlicedFile(file: File) {
  const maxBytes=100*1024*1024;
  if(file.size>maxBytes)throw new Error('Choose a sliced file under 100 MB.');
  const name=file.name.toLowerCase();
  if(name.endsWith('.gcode')) return readSlicedFilament(await file.text());
  if(!name.endsWith('.3mf')) throw new Error('Choose a .gcode file or a sliced .gcode.3mf archive.');
  const {unzip}=await import('fflate');
  const bytes=new Uint8Array(await file.arrayBuffer());
  let plates=0;
  const files=await new Promise<Record<string,Uint8Array>>((resolve,reject)=>{
    unzip(bytes,{
      filter:entry=>{
        if(!/\.gcode$/i.test(entry.name))return false;
        plates++;
        return plates===1&&entry.originalSize<=maxBytes;
      }
    },(error,items)=>error?reject(error):resolve(items));
  });
  if(plates!==1)throw new Error('Export one sliced plate at a time.');
  const [plate]=Object.values(files);
  if(!plate)throw new Error('The sliced plate exceeds the 100 MB limit.');
  return readSlicedFilament(new TextDecoder().decode(plate));
}
