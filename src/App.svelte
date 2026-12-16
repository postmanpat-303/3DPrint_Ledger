
<script lang="ts">
  import WindowBar from './WindowBar.svelte';
  import { onMount, tick } from 'svelte';
  import { invoke, isTauri } from '@tauri-apps/api/core';
  import { methods,categories,today,money,euro,date,cents,previewUnitCost,filamentRates,parseSupplierOrder,filamentGrams,filamentKilograms,filamentKinds,groupFilament } from './types';
  import type { Ledger,Reseller,Product,Order,Expense,Attachment,Method,FilamentKind,FilamentLot,Printer } from './types';
  import { geeetechClipboardHtml,parseGeeetechOrder } from './geeetech';
  import { readSlicedPlate,printElectricity,printDuration,SlicedPlateChoice } from './sliced-file';
  import { footballTeams, isSportTelefon } from './football-teams';
  import { printerSpecs,printerSpecsForLink } from './printer-specs';

  const pages=['Orders','Overview','Resellers','Products','Filament','Printers','Expenses','Reports','Settings','About'] as const;
  const healthyStockRolls=4;
  let appVersion=$state(''), updateBusy=$state(false), updateStatus=$state('');
  let update=$state<{version:string;tag:string}|null>(null);
  type Page=typeof pages[number];
  let page=$state<Page>('Orders');
  let ledger=$state<Ledger>({resellers:[],products:[],assignments:[],orders:[],payments:[],expenses:[],supplier_orders:[],filament:[],filament_events:[],filament_recipes:[],printers:[],settings:{}});
  let printer=$state(blankPrinter());
  const manufacturerSpecs=$derived(printerSpecs(printer.model));
  let fetchingPrinter=$state(false);
  let printerPreviewNotice=$state('');
  const recipeMaterials=['PETG','PLA'] as const;
  type RecipeMaterial=typeof recipeMaterials[number];
  let recipeMaterial=$state<RecipeMaterial>('PETG');
  let recipeDraft=$state<{material:RecipeMaterial;colour:string;grams:string;slot?:number;swatch?:string}[]>([]);
  let slicedSlots=$state<Awaited<ReturnType<typeof readSlicedPlate>>['slots']>([]);
  let slicedCount=$state<number|undefined>(1);
  let plateSeconds=$state<number|null>(null);
  let printPrinter=$state<number|null>(null);
  let rateInput=$state('');
  let rateError=$state(''), rateSaved=$state(false);
  const savedRate=$derived(ledger.settings.electricity_rate_10000===undefined?null:Number(ledger.settings.electricity_rate_10000)/10000);
  const printWatts=$derived(ledger.printers.find(p=>p.id===printPrinter)?.measured_watts);
  const energyEstimate=$derived(plateSeconds&&printWatts&&savedRate!==null&&slicedCount&&slicedCount>0
    ?printElectricity(plateSeconds,printWatts,savedRate,slicedCount):null);
  let readingSlice=$state(false);
  let sliceFile=$state<File|null>(null);
  let sliceChoices=$state<string[]>([]);
  let sliceChoice=$state('');
  let importedSlice=$state('');
  let bedWarning=$state(false);
  let slicing=$state(false);
  let localSlicer=$state('snapmaker');
  let localPlate=$state(1);
  let manualSlice=$state(false);
  const usedSlots=$derived(slicedSlots.filter(slot=>slot.grams>0&&slot.grams<=100000));
  const slicedMaterials=$derived([...new Set(usedSlots.map(slot=>slot.material).filter(Boolean))]);
  let importText=$state('');
  let importDate=$state('');
  let importReference=$state('');
  let importMethod=$state<Method>('Other');
  const geeetechOrder=$derived(parseGeeetechOrder(importText));
  const stockImages=$derived(new Map(ledger.expenses.map(e=>[e.id,e.stock_photo?photos[e.stock_photo]:e.stock_image])));
  let filamentDetails=$state({id:0,colour:'',supplier:'',spent_on:''});
  let loaded=$state(false), busy=$state(false), nasBusy=$state(false);
  const themes=[
    ['light','Light','#f4f6fa','#17263a','#265cb8'],
    ['dark','Dark','#141b28','#28384c','#90b8ff'],
    ['synthwave','Synthwave','#17102d','#fe70bd','#59eafa'],
    ['soul','Dark Soul','#101112','#56595e','#e7e4dc'],
    ['copper','Copper Lover','#251b17','#cf8155','#ffca98']
  ];
  let theme=$state(themes.find(([id])=>id===localStorage.getItem('theme'))?.[0]??'light');
  function chooseTheme(id:string){
    theme=id;
    localStorage.setItem('theme',id);
  }
  let creditSearch=$state('');
  const credits=__LEDGER_CREDITS__;
  const repository='https://github.com/postmanpat-303/3DPrint_Ledger';
  function openProject(event:MouseEvent,coffee=false){
    if(isTauri()){
      event.preventDefault();
      invoke(coffee?'open_coffee':'open_project').catch(fail);
    }
  }
  let error=$state(''), notice=$state(''), search=$state(''), editor=$state('');
  let month=$state(today().slice(0,7)), folder=$state(''), restorePath=$state('');
  let history=$state<number|null>(null), photos=$state<Record<number,string>>({});
  let dialog:HTMLDialogElement;
  let reseller=$state(blankReseller()), product=$state(blankProduct()), expense=$state(blankExpense());
  let filamentPurchase=$state<number|null>(null);
  let movement=$state(blankMovement());
  let stockUse=$state({request:'', lots:[] as number[], label:'', kilos:undefined as number|undefined, used_on:''});
  const filamentStock=$derived(ledger.filament.filter(lot=>!lot.stock_retired));
  const retiredFilament=$derived(ledger.filament.filter(lot=>lot.stock_retired));
  let stockRemoval=$state<FilamentLot|null>(null);
  const filamentActivity=$derived(ledger.filament_events??[]);
  const filamentGroups=$derived(groupFilament(filamentStock));
  const filamentUntracked=$derived(ledger.expenses.filter(entry=>entry.category==='Filament'&&!entry.spool_grams));
  const visibleFilament=$derived.by(()=>{
    if(filamentPurchase!==null) return groupFilament(filamentStock.filter(lot=>lot.expense_id===filamentPurchase));
    const terms=search.toLowerCase().trim().split(/\s+/).filter(Boolean);
    if(!terms.length) return filamentGroups;
    return groupFilament(filamentStock.filter(lot=>{
      const description=[lot.material,lot.colour,lot.supplier].join(' ').toLowerCase();
      return terms.every(term=>description.includes(term));
    }));
  });
  const filamentTotal=$derived(filamentStock.reduce((sum,lot)=>sum+lot.remaining_grams,0));
  const filamentValue=$derived(filamentStock.reduce((sum,lot)=>sum+Math.round(lot.cents*(lot.remaining_grams/lot.bought_grams)),0));
  const filamentLow=$derived(filamentGroups.filter(group=>stockLabel(group.lots)!=='In stock').length);
  function colourCost(line:{material:string;colour:string;grams:string}){
    const colour=line.colour.trim().toLowerCase();
    const grams=Number(line.grams.replace(',','.'));
    const purchase=filamentStock.filter(lot=>lot.material?.trim().toUpperCase()===line.material
      && lot.colour?.trim().toLowerCase()===colour && lot.bought_grams>0)
      .sort((a,b)=>b.spent_on.localeCompare(a.spent_on)||b.expense_id-a.expense_id)[0];
    if(!colour||!Number.isFinite(grams)||grams<=0||!purchase)return null;
    return grams*purchase.cents/purchase.bought_grams;
  }
  let slotColours=$state<Record<number,string>>({});
  let beforeImport=$state<{material:RecipeMaterial;seconds:number|null;count:number|undefined;printer:number|null}|null>(null);
  const importedLines=$derived(usedSlots.map(slot=>({
    material:recipeMaterial,colour:slotColours[slot.slot]??'',slot:slot.slot,
    grams:slicedCount&&slicedCount>0?(Math.round(slot.grams*1000000/(slicedCount*10000))/100).toFixed(2):''
  })));
  const activeRecipe=$derived(slicedSlots.length
    ?[...recipeDraft.filter(line=>line.material!==recipeMaterial),...importedLines]
    :recipeDraft);
  const incompatible=$derived(slicedMaterials.some(material=>material!==recipeMaterial));
  const recipeFilamentCost=$derived.by(()=>{
    if(slicedSlots.length&&incompatible)return null;
    const lines=activeRecipe.filter(line=>line.material===recipeMaterial);
    if(!lines.length)return null;
    let centsPerItem=0;
    for(const line of lines){
      const cost=colourCost(line);
      if(cost===null)return null;
      centsPerItem+=cost;
    }
    return centsPerItem;
  });
  const liveCost=$derived.by(()=>{
    const hourly=ledger.printers.find(p=>p.id===printPrinter)?.wear_cents??0;
    const wear=plateSeconds&&slicedCount?plateSeconds*hourly/(3600*slicedCount):0;
    return previewUnitCost(recipeFilamentCost,energyEstimate?.itemCents??null,wear,
      product.packaging,product.labour,product.amount);
  });
  const movementLot=$derived(filamentStock.find(lot=>lot.expense_id===movement.expense_id));
  const movementLimit=$derived(movementLot?(movement.kind==='Return'?movementLot.manual_used_grams:Math.floor(movementLot.remaining_grams)):0);
  let supplierSummary=$state('');
  const parsedOrder=$derived(parseSupplierOrder(supplierSummary));
  const enteredExpenseTotal=$derived.by(()=>{
    try {return cents(expense.amount);} catch {return null;}
  });
  const orderCandidate=$derived(parsedOrder??(enteredExpenseTotal?{total:enteredExpenseTotal,reference:undefined}:null));
  let assignments=$state<Record<number,string>>({}), quantities=$state<Record<number,number|undefined>>({});
  let amounts=$state<Record<number,string>>({});
  let file=$state<Attachment|null>(null), removeFile=$state(false);
  let target=$state<Order|null>(null), owner=$state(0), direct=$state(false);
  let orderNotes=$state('');
  let teamQuantities=$state<Record<number,Record<string,number|undefined>>>({});
  let request=$state(''), orderDate=$state(today()), soldOn=$state(today()), fulfilledOn=$state(today()), paidOn=$state(today());
  let paid=$state(true), fulfilled=$state(true), refund=$state(false), note=$state(''), method=$state<Method>('Cash');
  const catalogue=$derived(ledger.assignments.filter(a=>a.reseller===owner).flatMap(a=>{
    const p=ledger.products.find(p=>p.id===a.product&&!p.archived);
    return p?[{...p,price:a.price??p.price}]:[];
  }));
  const openOrders=$derived(ledger.orders.filter(o=>o.status!=='Fulfilled'));
  const sold=$derived(ledger.orders.filter(o=>o.sold_on?.startsWith(month)));
  const sales=$derived(sold.reduce((sum,o)=>sum+o.total,0));
  const receipts=$derived(ledger.payments.filter(p=>p.paid_on.startsWith(month)).reduce((sum,p)=>sum+p.amount,0));
  const costs=$derived(ledger.expenses.filter(e=>e.spent_on.startsWith(month)).reduce((sum,e)=>sum+e.cents,0));
  const outstanding=$derived(ledger.orders.filter(o=>o.sold_on).reduce((sum,o)=>sum+o.total-o.paid,0));
  const balances=$derived(ledger.orders.filter(o=>o.reseller===owner&&(refund?o.paid>0:o.total>o.paid)));
  const chosen=$derived(catalogue.filter(p=>(quantities[p.id]||0)>0));
  const total=$derived(chosen.reduce((sum,p)=>sum+(quantities[p.id]||0)*p.price,0));
  function blankReseller(){return {id:null as number|null,business:'',person:'',address:'',email:'',phone:'',notes:'',archived:false,method:'Cash' as Method};}
  function blankProduct(){return {packaging:'',labour:'',id:null as number|null,name:'',amount:'',archived:false,photo:null as number|null};}
  function blankPrinter(){return {id:null as number|null,name:'',model:'',printer_url:'',build_volume:'',measured_watts:undefined as number|undefined,purchase:'',wear:'',notes:'',photo:null as number|null};}
  function blankExpense(){return {id:null as number|null,supplier:'',category:'Filament',spent_on:today(),amount:'',quantity:1 as number|undefined,method:'Other' as Method,receipt:null as number|null,material:'PETG',colour:'',spool_grams:1000 as number|undefined,order_reference:'',order_total:null as number|null};}
  function blankMovement(){
    return {request:'',expense_id:0,kilos:undefined as number|undefined,kind:'Used' as FilamentKind,used_on:today(),note:''};
  }
  function fail(e:unknown){error=e instanceof Error?e.message:String(e);}
  async function refresh(){
    ledger=await invoke<Ledger>('read_ledger');
    const needed=new Set([
      ...ledger.products.map(p=>p.photo),
      ...ledger.printers.map(p=>p.photo),
      ...ledger.expenses.map(e=>e.stock_photo),
    ].filter((id):id is number=>id!=null&&!photos[id]));
    await Promise.all([...needed].map(async id=>{
      try {const f=await invoke<Attachment>('attachment',{id});photos[id]='data:'+f.mime+';base64,'+f.data;}catch(e){fail(e);}
    }));
  }
  onMount(()=>{

    invoke<string>('app_version').then(version=>appVersion=version).catch(()=>{});
    refresh().then(()=>{folder=ledger.settings.backup_folder||'';rateInput=savedRate===null?'':String(savedRate);loaded=true;}).catch(fail);
    const interval=setInterval(()=>{if(page==='Settings'&&!editor&&!nasBusy)refresh().catch(fail);},15000);
    return ()=>clearInterval(interval);
  });
  function go(p:Page){page=p;history=null;filamentPurchase=null;search='';error='';notice='';}
  async function show(name:string){editor=name;error='';notice='';await tick();if(!dialog.open)dialog.showModal();}
  function close(){dialog.close();editor='';error='';}
  function editReseller(r?:Reseller){
    reseller=r?{...r,archived:!!r.archived}:blankReseller();
    assignments=Object.fromEntries(ledger.assignments.filter(a=>a.reseller===r?.id).map(a=>[a.product,a.price===null?'':euro(a.price)]));
    show('Reseller');
  }
  function editProduct(p?:Product){
    product=p?{...p,packaging:p.packaging_cents?euro(p.packaging_cents):'',labour:p.labour_cents?euro(p.labour_cents):'',archived:!!p.archived,amount:euro(p.price)}:blankProduct();
    recipeDraft=ledger.filament_recipes.filter(line=>line.product_id===p?.id)
      .map(line=>({material:line.material,colour:line.colour,grams:String(line.centigrams/100)}));
    recipeMaterial=p?.cost_material??recipeDraft[0]?.material??'PETG';
    const estimate=ledger.print_estimates?.find(entry=>entry.product_id===p?.id);
    slicedSlots=[];slicedCount=estimate?.plate_items??1;
    beforeImport=null;slotColours={};bedWarning=false;sliceFile=null;sliceChoices=[];sliceChoice='';importedSlice='';
    plateSeconds=estimate?.plate_seconds??null;printPrinter=estimate?.printer_id??null;
    file=null;removeFile=false;show('Product');
  }
  function editPrinter(p?:Printer){
    printer=p?{...p,measured_watts:p.measured_watts??undefined,purchase:p.purchase_cents===null?'':euro(p.purchase_cents),wear:p.wear_cents===null?'':euro(p.wear_cents)}:blankPrinter();
    file=null;removeFile=false;printerPreviewNotice='';show('Printer');
  }
  async function fetchPrinter(){
    if(fetchingPrinter)return;
    fetchingPrinter=true;error='';printerPreviewNotice='';
    const link=printer.printer_url.trim();
    try {
      const preview=await invoke<{title:string;image:Attachment|null}>('printer_preview',{link});
      if(editor!=='Printer'||printer.printer_url.trim()!==link)return;
      if(!printer.model)printer.model=printerSpecsForLink(link)?.model??preview.title;
      if(!printer.name)printer.name=printer.model;
      if(preview.image){file=preview.image;removeFile=false;}
      printerPreviewNotice=preview.image?'Product photo ready to save.':'Product name loaded. You can add a photo below.';
    } catch(e){if(editor==='Printer')fail(e);}
    finally{fetchingPrinter=false;}
  }
  async function addFleet(){
    if(busy)return;
    busy=true;error='';
    try{await write('printer_fleet',{});await refresh();notice='Workshop printers added.';}
    catch(e){fail(e);}finally{busy=false;}
  }
  function loadTelefonRecipe(){
    const material=recipeMaterial;
    recipeDraft.push(
      {material,colour:'Cream',grams:'66.31',slot:1},
      {material,colour:'',grams:'1.43',slot:2},
      {material,colour:'Green',grams:'52.34',slot:3},
      {material,colour:'Grey',grams:'32.91',slot:4}
    );
  }
  async function importSlice(event:Event){
    const input=event.currentTarget as HTMLInputElement;
    const picked=input.files?.[0];
    if(!picked||readingSlice)return;
    input.value='';
    discardImport();
    beforeImport={material:recipeMaterial,seconds:plateSeconds,count:slicedCount,printer:printPrinter};
    localPlate=1;sliceFile=picked;sliceChoices=[];sliceChoice='';importedSlice='';
    await loadSlice(picked);
  }
  async function sliceLocally(){
    const project=sliceFile;
    if(!project||readingSlice||!Number.isInteger(localPlate)||localPlate<1||localPlate>255||!window.confirm('Slice plate '+localPlate+' with the printer settings saved in this project? Only use trusted files. Nothing will be sent to a printer.'))return;
    slicing=true;readingSlice=true;error='';
    try{
      const data=await invoke<ArrayBuffer>('slice_3mf',await project.arrayBuffer(),{
        headers:{'x-slicer':localSlicer,'x-plate':String(localPlate)}
      });
      if(editor!=='Product'||sliceFile!==project)return;
      const sliced=new File([data],project.name+' (plate '+localPlate+').gcode.3mf');
      const result=await readSlicedPlate(sliced);
      if(!result.slots.length||result.manual)throw new Error('No sliced weights returned. Check the printer profile or enter the preview weights.');
      if(editor!=='Product'||sliceFile!==project)return;
      sliceFile=sliced;
      applySlice(sliced,result);
    }catch(e){if(sliceFile===project)fail(e);}
    finally{slicing=false;readingSlice=false;}
  }
  function applySlice(picked:File,result:Awaited<ReturnType<typeof readSlicedPlate>>,plate?:string){
    const {slots,seconds,manual,bedWarning:warning}=result;
    slotColours={};
    bedWarning=!!warning;manualSlice=!!manual;slicedSlots=slots;plateSeconds=seconds;slicedCount=1;
    importedSlice=picked.name+(plate?' / '+plate.split('/').at(-1):'');
    sliceChoices=[];sliceChoice='';
    const materials=[...new Set(slots.map(slot=>slot.material).filter(Boolean))];
    if(materials.length===1&&(materials[0]==='PETG'||materials[0]==='PLA'))recipeMaterial=materials[0];
  }
  async function loadSlice(picked:File, plate?:string){
    readingSlice=true;slicedSlots=[];manualSlice=false;bedWarning=false;error='';
    try {
      const result=await readSlicedPlate(picked,plate);
      if(editor!=='Product'||sliceFile!==picked)return;
      applySlice(picked,result,plate);
    }catch(e){
      if(editor==='Product'&&sliceFile===picked){
        if(e instanceof SlicedPlateChoice) sliceChoices=e.plates;
        else fail(e);
      }
    }
    finally{readingSlice=false;}
  }
  function discardImport(){
    if(beforeImport){
      recipeMaterial=beforeImport.material;plateSeconds=beforeImport.seconds;
      slicedCount=beforeImport.count;printPrinter=beforeImport.printer;
    }
    beforeImport=null;slotColours={};slicedSlots=[];sliceFile=null;
    importedSlice='';sliceChoice='';sliceChoices=[];manualSlice=false;bedWarning=false;error='';
  }
  function recipeForSave(){
    if(readingSlice||sliceChoices.length)throw new Error('Finish the import or cancel it first.');
    if(slicedSlots.length){
      if(incompatible)throw new Error('Choose a matching single material for this recipe.');
      if(!usedSlots.length||slicedSlots.some(slot=>!Number.isFinite(slot.grams)||slot.grams<0||slot.grams>100000))
        throw new Error('Calculate the plate or enter its weights before saving.');
      if(!slicedCount||!Number.isInteger(slicedCount)||slicedCount<1)throw new Error('Enter the number of items on the plate.');
    }
    const weights=new Map<string,{material:RecipeMaterial;colour:string;centigrams:number}>();
    for(const line of activeRecipe){
      const grams=line.grams.trim().replace(',','.');
      if(!line.colour.trim() || !/^\d{1,6}(\.\d{1,2})?$/.test(grams) || Number(grams)<=0){
        throw new Error('Every filament recipe line needs a colour and a positive weight with up to two decimals.');
      }
      const colour=line.colour.trim();
      const key=JSON.stringify([line.material,colour.toLowerCase()]);
      const weight=weights.get(key)??{material:line.material,colour,centigrams:0};
      weight.centigrams+=Math.round(Number(grams)*100);
      weights.set(key,weight);
    }
    return [...weights.values()];
  }
  function editExpense(e?:Expense){expense=e?{...e,amount:euro(e.cents),material:e.material??'',colour:e.colour??'',spool_grams:e.spool_grams??undefined,order_reference:e.order_reference??''}:blankExpense();supplierSummary='';file=null;removeFile=false;show('Expense');}
  function editFilamentDetails(id:number){
    const entry=ledger.expenses.find(e=>e.id===id);
    if(!entry)return;
    filamentDetails={id,colour:entry.colour??'',supplier:entry.supplier,spent_on:entry.spent_on};
    file=null;removeFile=false;show('Edit filament details');
  }
  function buyFilamentAgain(lot:FilamentLot){
    editExpense();
    expense.supplier=lot.supplier;
    expense.quantity=lot.quantity;
    expense.material=lot.material??'';
    expense.colour=lot.colour??'';
    expense.spool_grams=lot.spool_grams;
  }
  function importGeeetech(){
    importText='';importDate='';importReference='';importMethod='Other';
    show('Import Geeetech order');
  }
  function pasteGeeetech(event:ClipboardEvent){
    const html=event.clipboardData?.getData('text/html');
    if(!html)return;
    const converted=geeetechClipboardHtml(html);
    if(parseGeeetechOrder(converted)){
      event.preventDefault();
      importText=converted;
    }
  }
  function viewFilament(expenseId:number){
    go('Filament');
    filamentPurchase=expenseId;
  }
  async function viewExpense(expenseId:number){
    go('Expenses');
    await tick();
    const row=document.getElementById('expense-'+expenseId);
    row?.focus({preventScroll:true});
    row?.scrollIntoView({block:'center'});
  }
  function recordMovement(lot:FilamentLot,kind:FilamentKind){
    movement={...blankMovement(),request:crypto.randomUUID(),expense_id:lot.expense_id,kind};
    show('Record filament');
  }
  function recordStockUse(group:ReturnType<typeof groupFilament>[number]){
    stockUse={request:crypto.randomUUID(),lots:group.lots.map(lot=>lot.expense_id),
      label:group.material+' / '+group.colour,kilos:group.remaining>=1000?1:undefined,used_on:today()};
    show('Use filament');
  }
  function stockLabel(lots:FilamentLot[]){
    const rolls=lots.reduce((total,lot)=>total+lot.remaining_grams/lot.spool_grams,0);
    return rolls<=0?'Empty':rolls<healthyStockRolls-1e-9?'Low stock':'In stock';
  }
  const filamentTone = {Empty:'red','Low stock':'amber','In stock':'green'};
  async function checkForUpdate(){
    if(updateBusy)return;
    updateBusy=true;update=null;updateStatus='';
    try{
      update=await invoke<{version:string;tag:string}|null>('check_for_update');
      updateStatus=update?'Version '+update.version+' is available.':'You’re running the latest version.';
    }catch(error){updateStatus=String(error);}
    finally{updateBusy=false;}
  }
  async function openUpdateDownload(tag:string){
    try{await invoke('open_update_download',{tag});}
    catch(error){updateStatus=String(error);}
  }
  const movementTone: Record<FilamentKind,string> = {Used:'purple',Waste:'amber',Return:'blue'};
  function linkSupplierOrder(checked:boolean) {
    if (!checked) {
      expense.order_reference='';
      expense.order_total=null;
      return;
    }
    if (!orderCandidate) return;
    expense.order_total=orderCandidate.total;
    expense.order_reference=orderCandidate.reference??'';
    expense.amount=euro(orderCandidate.total);
  }
  const expenseRates=$derived.by(()=>{
    try {return filamentRates(cents(expense.amount),expense.quantity,expense.spool_grams);}
    catch {return null;}
  });
  function newOrder(id=0){
    const active=ledger.resellers.filter(r=>!r.archived);
    owner=active.some(r=>r.id===id)?id:active.length===1?active[0].id:0;
    quantities={};teamQuantities={};orderDate=today();orderNotes='';request=crypto.randomUUID();direct=false;show('New order');
  }
  function setTeamQuantity(product:number,team:string,input:HTMLInputElement){
    const value=input.value===''?0:input.valueAsNumber;
    if(!Number.isInteger(value)||value<0||value>100000)return;
    const teams={...teamQuantities[product],[team]:value};
    teamQuantities[product]=teams;
    quantities[product]=Object.values(teams).reduce<number>((sum,count)=>sum+(count??0),0);
  }
  function repeat(){
    const last=ledger.orders.find(o=>o.reseller===owner);
    if(!last)return;
    const items=last.items.filter(i=>catalogue.some(p=>p.id===i.product));
    quantities=Object.fromEntries(items.map(i=>[i.product,i.qty]));
    teamQuantities=Object.fromEntries(items.map(i=>[i.product,{...i.teams}]));
  }
  function canCorrectOrder(o:Order){
    return !o.sold_on&&o.status!=='Fulfilled'&&o.items.every(i=>i.fulfilled===0)
      &&!ledger.payments.some(p=>p.lines.some(line=>line.order_id===o.id));
  }
  function editOrder(o:Order){
    target=o;orderDate=o.ordered_on;orderNotes=o.notes;
    quantities=Object.fromEntries(o.items.map(i=>[i.product,i.qty]));
    show('Edit order');
  }
  function sale(o:Order){target=o;soldOn=today();fulfilledOn=today();paidOn=today();paid=o.total>o.paid;fulfilled=o.status!=='Fulfilled';method=o.method;show('Mark as sold');}
  function fulfil(o:Order){target=o;fulfilledOn=today();quantities={};show('Fulfil items');}
  function payer(id:number){owner=id;amounts={};method=ledger.resellers.find(r=>r.id===id)?.method??'Cash';}
  function payment(o?:Order){
    payer(o?.reseller??0);paidOn=today();note='';refund=false;request='payment:'+crypto.randomUUID();
    if(o&&o.total>o.paid)amounts[o.id]=euro(o.total-o.paid);
    show('Record payment');
  }
  async function upload(event:Event){
    const input=event.currentTarget as HTMLInputElement;
    const picked=input.files?.[0];file=null;error='';
    if(!picked)return;
    if(picked.size>10*1024*1024){input.value='';error='Choose a file up to 10 MB.';return;}
    const reader=new FileReader();
    reader.onload=()=>{file={mime:picked.type,data:String(reader.result).split(',')[1]};removeFile=false;};
    reader.onerror=()=>fail(reader.error);
    reader.readAsDataURL(picked);
  }
  const write=(action:string,data:unknown)=>invoke<number>('write_ledger',{action,data});
  async function saveEnergyRate(){
    if(busy)return;
    rateError='';rateSaved=false;
    const value=rateInput.trim().replace(/^€\s*/, '').replace(',','.');
    if(!/^\d{1,3}(\.\d{1,4})?$/.test(value)||Number(value)>100){rateError='Enter a rate from 0 to 100 EUR/kWh with up to four decimals.';return;}
    busy=true;
    try {
      await write('energy_rate',{rate:Math.round(Number(value)*10000)});
      await refresh();
      rateInput=String(savedRate);
      rateSaved=true;
    } catch(e){rateError=e instanceof Error?e.message:String(e);}finally{busy=false;}
  }
  async function submit(event:SubmitEvent){
    event.preventDefault();if(busy)return;busy=true;error='';
    let next:number|null=null;
    try{
      switch(editor){
        case 'Reseller':
          await write('reseller',{...reseller,assignments:Object.entries(assignments).map(([id,p])=>({product:Number(id),price:p.trim()?cents(p):null}))});break;
        case 'Product':
          if(plateSeconds&&(!slicedCount||!Number.isInteger(slicedCount)||slicedCount<1))throw new Error('Enter the number of items on the plate.');
          await write('product',{...product,cost_material:recipeMaterial,
            packaging_cents:product.packaging.trim()?cents(product.packaging):0,
            labour_cents:product.labour.trim()?cents(product.labour):0,price:cents(product.amount),file,remove_photo:removeFile,recipes:recipeForSave(),
            print_estimate:{printer_id:printPrinter,plate_seconds:plateSeconds,plate_items:slicedCount}});break;
        case 'Printer':
          await write('printer',{...printer,purchase_cents:printer.purchase.trim()?cents(printer.purchase):null,wear_cents:printer.wear.trim()?cents(printer.wear):null,file,remove_photo:removeFile});break;
        case 'Import Geeetech order':
          if(!geeetechOrder)throw new Error('Paste a complete Geeetech order first.');
          await write('supplier_import',{...geeetechOrder,reference:importReference,spent_on:importDate,method:importMethod});
          go('Expenses');
          break;
        case 'Expense':
          await write('expense',{...expense,cents:cents(expense.amount),file,remove_receipt:removeFile});
          if(page==='Filament'&&expense.id===null){filamentPurchase=null;search='';}
          break;
        case 'Edit filament details':
          await write('filament_details',{id:filamentDetails.id,colour:filamentDetails.colour,file,remove_photo:removeFile});
          search='';
          break;
        case 'Remove filament from stock':
          if(stockRemoval)await write('retire_filament',{id:stockRemoval.expense_id});
          filamentPurchase=null;
          break;
        case 'Reset filament stock':
          await write('reset_filament_stock',{});
          filamentPurchase=null;search='';
          break;
        case 'Restore filament to stock':
          if(stockRemoval)await write('restore_filament',{id:stockRemoval.expense_id});
          search='';
          break;
        case 'Record filament':
          await write('filament_event',{...movement,grams:Math.round((movement.kilos??0)*1000)});break;
        case 'Use filament':
          await write('filament_use',{...stockUse,grams:Math.round((stockUse.kilos??0)*1000)});break;
        case 'New order': {
          const items=catalogue.map(p=>{
            const qty=quantities[p.id]??0;
            const teams=isSportTelefon(p.name)
              ? Object.fromEntries(Object.entries(teamQuantities[p.id]??{}).filter(([,count])=>count!==undefined&&count!==0))
              : {};
            const counts=Object.values(teams);
            if(qty>100000)throw new Error('An order line can contain up to 100,000 boxes.');
            if(counts.some(count=>!Number.isInteger(count)||(count??0)<1)
              || counts.reduce<number>((sum,count)=>sum+(count??0),0)>qty){
              throw new Error('Football team quantities cannot exceed the total Sport Telefon boxes.');
            }
            return {product:p.id,qty,teams};
          }).filter(item=>item.qty>0);
          const id=await write('order',{request,reseller:owner,ordered_on:orderDate,notes:orderNotes,items});
          if(direct)next=id;break;
        }
        case 'Edit order':
          if(target)await write('edit_order',{id:target.id,ordered_on:orderDate,notes:orderNotes,
            items:target.items.map(i=>({product:i.product,qty:quantities[i.product]}))});break;
        case 'Delete order':
          if(target)await write('delete_order',{id:target.id});break;
        case 'Edit order notes':
          if(target)await write('order_notes',{id:target.id,notes:orderNotes});break;
        case 'Mark as sold':
          if(target)await write('sale',{id:target.id,sold_on:soldOn,fulfilled_on:fulfilled?fulfilledOn:null,payment:paid?{paid_on:paidOn,method,expected:target.total-target.paid}:null});break;
        case 'Fulfil items':
          if(target)await write('fulfil',{id:target.id,fulfilled_on:fulfilledOn,items:target.items.filter(i=>(quantities[i.product]||0)>0).map(i=>({product:i.product,qty:quantities[i.product]}))});break;
        case 'Record payment':
          await write('payment',{request,reseller:owner,paid_on:paidOn,method,note,lines:Object.entries(amounts).filter(([,n])=>n.trim()).map(([id,n])=>({order_id:Number(id),amount:cents(n)*(refund?-1:1)}))});break;
        case 'Restore backup':
          notice='Restored. Safety copy: '+await invoke<string>('restore_backup',{file:restorePath.trim()});photos={};break;
      }
      const restored=editor==='Restore backup', deleted=editor==='Delete order';close();if(!restored)notice=deleted?'Order deleted.':'Saved.';
      await refresh();if(restored){folder=ledger.settings.backup_folder||'';rateInput=savedRate===null?'':String(savedRate);}
      const order=ledger.orders.find(o=>o.id===next);if(order)sale(order);
    }catch(e){fail(e);}finally{busy=false;}
  }
  async function status(o:Order,value:string){try{await write('status',{id:o.id,status:value});await refresh();}catch(e){fail(e);}}
  async function backup(now:boolean){
    if(nasBusy)return;nasBusy=true;error='';notice='';
    try{
      if(now)notice='Backup saved to '+await invoke<string>('backup_now');
      else{await invoke('backup_folder',{folder:folder.trim()});notice='Backup folder saved.';}
    }catch(e){fail(e);}finally{await refresh().catch(fail);nasBusy=false;}
  }
  function download(name:string,blob:Blob){
    const url=URL.createObjectURL(blob);const a=document.createElement('a');a.href=url;a.download=name;a.click();setTimeout(()=>URL.revokeObjectURL(url),2000);
  }
  let exportingCsv=$state<string|null>(null);
  async function exportCsv(kind:string){
    if(exportingCsv)return;
    exportingCsv=kind;error='';notice='';
    try{
      const path=await invoke<string>('export_csv',{kind,month});
      notice='CSV saved to '+path;
    }catch(e){fail(e);}finally{exportingCsv=null;}
  }
  async function receipt(id:number){
    try{const f=await invoke<Attachment>('attachment',{id});download('receipt-'+id+'.'+f.mime.split('/')[1],new Blob([Uint8Array.from(atob(f.data),c=>c.charCodeAt(0))],{type:f.mime}));}catch(e){fail(e);}
  }
  const fulfilmentTone: Record<string,string> = {Printing:'purple',Ready:'blue',Fulfilled:'green'};
  const paymentTone: Record<string,string> = {Paid:'green','Part-paid':'amber',Unpaid:'amber',Deposit:'blue'};
  function paymentLabel(o:Order){return o.paid>=o.total?'Paid':o.paid>0?(o.sold_on?'Part-paid':'Deposit'):(o.sold_on?'Unpaid':'No payment');}
</script>

<div class:dark={theme!=='light'} class="shell" data-theme={theme}>
  <WindowBar/>
  <aside class="sidebar">
    <div class="brand"><span class="mark" aria-hidden="true">3D</span><div>3DPrint <strong>Ledger</strong><small>Workshop accounts{appVersion?' · v'+appVersion:''}</small></div></div>
    <nav aria-label="Main navigation">
      {#each pages as p, index}
        <button class:current={page===p} data-page={p} aria-current={page===p?'page':undefined} onclick={()=>go(p)}><span class="nav-print" style:--icon-index={index} aria-hidden="true"></span>{p}</button>
      {/each}
    </nav>
    <div class="local"><i></i> Local ledger</div>
  </aside>
  <main>
    <header class="topbar">
      <div><h1>{page}</h1>{#if page==='Overview'}<p>Sales, receipts and work in progress.</p>{:else if page==='Filament'}<p>Estimated stock from purchases, usage and waste.</p>{/if}</div>
      {#if loaded}
        <div class="actions">
          {#if page==='Resellers'}<button class="primary" onclick={()=>editReseller()}>+ Reseller</button>
          {:else if page==='Products'}<button class="primary purple" onclick={()=>editProduct()}>+ Product</button>
          {:else if page==='Printers'}<button class="primary purple" onclick={()=>editPrinter()}>+ Add printer</button>
          {:else if page==='Expenses'}<button onclick={importGeeetech}>Import Geeetech order</button><button class="primary amber" onclick={()=>editExpense()}>+ Expense</button>
          {:else if page==='Filament'}{#if filamentStock.length}<button onclick={()=>show('Reset filament stock')}>Reset stock</button>{/if}<button onclick={importGeeetech}>Import Geeetech order</button><button class="primary amber" onclick={()=>editExpense()}>+ Filament purchase</button>
          {:else if page==='Orders'||page==='Overview'}
            {#if page==='Orders'}<button onclick={()=>payment()}>Record payment</button>{/if}
            <button class="primary" onclick={()=>newOrder(history??0)}>+ New order</button>
          {/if}
        </div>
      {/if}
    </header>
    {#if error&&!editor}<p class="feedback error" role="alert">{error}</p>{/if}
    {#if notice&&!editor}<p class="feedback" role="status">{notice}</p>{/if}
    {#if !loaded}<p class="empty">Opening your local ledger.</p>
    {:else if page==='Overview'||page==='Reports'}
      <div class="toolbar"><label>Reporting month <input type="month" bind:value={month}></label></div>
      <section class="metrics" aria-label="Ledger totals">
        <article class="metric green"><span>Sales</span><strong>{money(sales)}</strong><small>{sold.length} sold orders</small></article>
        <article class="metric green"><span>Net receipts</span><strong>{money(receipts)}</strong><small>Payments less refunds</small></article>
        <article class="metric amber"><span>Expenses</span><strong>{money(costs)}</strong><small>Recorded purchases</small></article>
        <article class="metric amber"><span>Outstanding</span><strong>{money(outstanding)}</strong><small>All sold orders</small></article>
      </section>
      {#if page==='Overview'}
        <section class="panel">
          <div class="section-head"><div><h2>Production queue</h2><p>{openOrders.length} open orders</p></div><button onclick={()=>go('Orders')}>All orders</button></div>
          {#each openOrders.slice(0,8) as o}
            <div class="line"><div><strong>{o.business}</strong><small>#{o.id} · {o.items.filter(i=>i.qty>i.fulfilled).map(i=>(i.qty-i.fulfilled)+' × '+i.name).join(', ')}</small></div><span class="badge" data-tone={fulfilmentTone[o.status]}>{o.status}</span></div>
          {:else}<p class="empty">New orders appear here until they're fulfilled.</p>{/each}
        </section>
        {#if !ledger.resellers.length||!ledger.products.length}
          <section class="panel section-head"><div><h2>Set up your catalogue</h2><p>Add products, then assign them to your resellers.</p></div>
          <div class="actions"><button onclick={()=>editProduct()}>Add product</button><button onclick={()=>editReseller()}>Add reseller</button></div></section>
        {/if}
      {:else}
        <section class="panel">
          <div class="section-head"><div><h2>Monthly cash flow</h2><p>Net receipts less recorded expenses</p></div><strong>{money(receipts-costs)}</strong></div>
          <div class="actions padded">
            <button disabled={exportingCsv!==null} onclick={()=>exportCsv('orders')}>{exportingCsv==='orders'?'Saving sales…':'Sales CSV'}</button>
            <button disabled={exportingCsv!==null} onclick={()=>exportCsv('payments')}>{exportingCsv==='payments'?'Saving receipts…':'Receipts CSV'}</button>
            <button disabled={exportingCsv!==null} onclick={()=>exportCsv('expenses')}>{exportingCsv==='expenses'?'Saving expenses…':'Expenses CSV'}</button>
          </div>
        </section>
      {/if}
    {:else if page==='Resellers'}
      <div class="toolbar"><input placeholder="Find a reseller" aria-label="Find a reseller" bind:value={search}></div>
      <section class="cards">
        {#each ledger.resellers.filter(r=>(r.business+' '+r.person).toLowerCase().includes(search.toLowerCase())) as r}
          <article class="panel reseller">
            <div class="section-head"><div><h2>{r.business}</h2><p>{r.person} · {r.method}</p></div>{#if r.archived}<span class="badge">Archived</span>{/if}</div>
            <div class="line"><span>Outstanding</span><strong>{money(ledger.orders.filter(o=>o.reseller===r.id&&o.sold_on).reduce((s,o)=>s+o.total-o.paid,0))}</strong></div>
            <div class="actions padded"><button onclick={()=>editReseller(r)}>Edit</button><button onclick={()=>{go('Orders');history=r.id;}}>History</button>{#if !r.archived}<button class="primary" onclick={()=>newOrder(r.id)}>Order</button>{/if}</div>
          </article>
        {:else}<p class="empty">{search?'No matching resellers.':'Add your first reseller and assign products to start taking orders.'}</p>{/each}
      </section>
    {:else if page==='Products'}
      <section class="cards catalogue">
        {#each ledger.products as p}
          {@const estimate=ledger.print_estimates?.find(entry=>entry.product_id===p.id)}
          {@const printer=estimate&&ledger.printers.find(entry=>entry.id===estimate.printer_id)}
          {@const cost=ledger.unit_costs?.find(c=>c.id===p.id)}
          {@const profit=cost?.total!=null?p.price-cost.total:null}
          <article class="panel product">
            {@render photo(p)}
            <div class="section-head"><div><h2>{p.name}</h2><p>{money(p.price)}{p.archived?' · Archived':''}</p></div><button onclick={()=>editProduct(p)}>Edit</button></div>
            <section class="unit-cost">
              <div><strong>Production cost</strong><strong>{cost?.total!=null?money(cost.total):'Incomplete'}</strong></div>
              {#if profit!==null}
                <div class:gain={profit>0} class:loss={profit<0}>
                  <span>{profit<0?'Est. loss':'Est. profit'}</span>
                  <strong>{money(Math.abs(profit))}{p.price>0?' · '+(profit*100/p.price).toFixed(1)+'%':''}</strong>
                </div>
              {:else}
                <small>
                  {#if !cost?.colours.length}Choose a material and enter recipe weights.
                  {:else if cost.filament===null}Match {cost.colours.filter(c=>c.cents===null).map(c=>c.colour).join(', ')} to a {p.cost_material} purchase.
                  {:else if !estimate}Add plate time and item count.
                  {:else if !printer?.measured_watts}Select a printer with measured watts.
                  {:else}Save the electricity rate in Settings.{/if}
                </small>
              {/if}
              {#if estimate}<small>{printDuration(estimate.plate_seconds)} per plate{cost?.electricity!=null?' · '+money(cost.electricity)+' power per item':''}</small>{/if}
              {#if cost}
                <details>
                  <summary>View cost breakdown</summary>
                  <small>Per item · {p.cost_material??'No material selected'}</small>
                  {#each cost.colours as c}
                    <div><span>{c.colour} · {filamentGrams(c.centigrams/100)}</span><span>{c.cents===null?'Unpriced':money(c.cents)}</span></div>
                  {/each}
                  <div><b>Filament</b><b>{cost.filament===null?'—':money(cost.filament)}</b></div>
                  {#if estimate}<small>{printer?.name??'No printer'} · {printDuration(estimate.plate_seconds)} for {estimate.plate_items} {estimate.plate_items===1?'item':'items'}</small>{/if}
                  <div><span>Electricity</span><span>{cost.electricity===null?'—':money(cost.electricity)}</span></div>
                  <div><span>Printer wear</span><span>{cost.wear===null?'—':money(cost.wear)}</span></div>
                  <div><span>Packaging</span><span>{money(p.packaging_cents??0)}</span></div>
                  <div><span>Labour</span><span>{money(p.labour_cents??0)}</span></div>
                  <small>Based on latest matching stock prices and the default selling price. Unset optional costs count as zero.</small>
                </details>
              {/if}
            </section>
          </article>
        {:else}<p class="empty">Add a product and upload a photo from your computer.</p>{/each}
      </section>
    {:else if page==='Orders'}
      <div class="toolbar"><input placeholder="Find an order" aria-label="Find an order" bind:value={search}>
      {#if history!==null}<button onclick={()=>history=null}>Clear filter</button><span>{ledger.resellers.find(r=>r.id===history)?.business}</span>{/if}</div>
      <section class="panel order-list">
        {#each ledger.orders.filter(o=>(history===null||o.reseller===history)&&(o.business+' '+o.id+' '+o.items.map(i=>i.name+' '+Object.keys(i.teams??{}).join(' ')).join(' ')+' '+o.notes).toLowerCase().includes(search.toLowerCase())) as o (o.id)}
          <details>
            <summary><span><strong>{o.business}</strong><small>#{o.id} · {date(o.ordered_on)}{o.sold_on?' · Sold '+date(o.sold_on):''}</small></span><span class="actions"><span class="badge" data-tone={fulfilmentTone[o.status]}>{o.status}</span><span class="badge" data-tone={paymentTone[paymentLabel(o)]}>{paymentLabel(o)}</span></span><strong>{money(o.total)}</strong></summary>
            {#each o.items as i}<div class="line"><span>{i.qty} × {i.name} · {money(i.price)} each
              {#if i.sale_cost_cents!=null}<small>At sale · {money(i.sale_cost_cents)} cost each · {money((i.price-i.sale_cost_cents)*i.qty)} estimated line profit</small>{/if}
            </span><small>{i.fulfilled}/{i.qty} fulfilled</small></div>
              {#if Object.keys(i.teams??{}).length}
                <div class="line"><small>{Object.entries(i.teams??{}).map(([team,count])=>count+' × '+team).join(' · ')}</small></div>
              {/if}
            {/each}
            {#if o.notes}<div class="line"><div><strong>Order notes</strong><div style="white-space: pre-wrap; overflow-wrap: anywhere">{o.notes}</div></div></div>{/if}
            {#each ledger.payments.filter(p=>p.lines.some(l=>l.order_id===o.id)) as p}
              <div class="line"><span>{p.amount<0?'Refund':'Payment'} · {date(p.paid_on)} · {p.method}{p.note?' · '+p.note:''}</span><strong>{money(p.lines.find(l=>l.order_id===o.id)?.amount??0)}</strong></div>
            {/each}
            <div class="actions padded">
              {#if o.status!=='Fulfilled'}
                <select aria-label="Production status" value={o.status} onchange={event=>status(o,event.currentTarget.value)}><option>Ordered</option><option>Printing</option><option>Ready</option></select>
                <button onclick={()=>fulfil(o)}>Fulfil items</button>
              {/if}
              {#if canCorrectOrder(o)}
                <button onclick={()=>editOrder(o)}>Edit order</button>
                <button class="danger" onclick={()=>{target=o;show('Delete order');}}>Delete order</button>
              {:else}
                <button onclick={()=>{target=o;orderNotes=o.notes;show('Edit order notes');}}>{o.notes?'Edit notes':'Add notes'}</button>
              {/if}
              <button onclick={()=>payment(o)}>Payment or refund</button>
              {#if !o.sold_on}<button class="primary green" onclick={()=>sale(o)}>Mark as sold</button>{/if}
              <span class="balance">Remaining <strong>{money(o.total-o.paid)}</strong></span>
            </div>
          </details>
        {:else}<p class="empty">No orders to show.</p>{/each}
      </section>
    {:else if page==='Expenses'}
      {#if ledger.supplier_orders.length}
        <section class="panel">
          <div class="section-head"><h2>Imported supplier orders</h2></div>
          {#each [...ledger.supplier_orders].reverse() as order (order.id)}
            <div class="line"><div><strong>{order.supplier}{order.reference?' / '+order.reference:''}</strong><small>{date(order.spent_on)} / {money(order.subtotal)} items + {money(order.shipping)} shipping</small></div><strong>{money(order.total)}</strong></div>
          {/each}
        </section>
      {/if}
      <section class="panel">
        {#each [...ledger.expenses].sort((a,b)=>b.spent_on.localeCompare(a.spent_on)||b.id-a.id) as e}
          {@const rates = filamentRates(e.cents,e.quantity,e.spool_grams)}
          <div class="line expense" id={'expense-'+e.id} tabindex="-1">
            <div>
              <strong>{e.supplier}</strong>
              <small>{e.category} / {date(e.spent_on)} / {e.method}</small>
              {#if e.order_total!==null}<small>Linked supplier order{e.order_reference?' '+e.order_reference:''} / {money(e.order_total)}</small>{/if}
              {#if e.supplier_order_id}<small>Imported order #{e.supplier_order_id} / includes allocated shipping</small>{/if}
              {#if e.category==='Filament' && e.spool_grams}
                <small>{e.quantity} x {e.spool_grams} g {[e.colour,e.material].filter(Boolean).join(' ')}{rates?' / '+money(rates.perRoll)+' per roll / '+money(rates.perKilo)+' per kg':''}</small>
              {:else}
                <small>Qty {e.quantity}</small>
              {/if}
            </div>
            <strong>{money(e.cents)}</strong>
            <div class="actions">
              {#if filamentStock.some(lot=>lot.expense_id===e.id)}<button onclick={()=>viewFilament(e.id)}>View stock</button>{/if}
              {#if e.receipt}<button onclick={()=>receipt(e.receipt!)}>Receipt</button>{/if}
              {#if !e.supplier_order_id}<button onclick={()=>editExpense(e)}>Edit</button>{/if}
            </div>
          </div>
        {:else}<p class="empty">Add filament, parts, electricity or other workshop expenses.</p>{/each}
      </section>
    {:else if page==='Filament'}
      {#if filamentStock.length}
        <section class="metrics filament-metrics" aria-label="Filament stock totals">
          <article class="metric green"><span>Estimated on hand</span><strong>{filamentKilograms(filamentTotal)}</strong></article>
          <article class="metric blue"><span>Tracked purchases</span><strong>{filamentStock.length}</strong></article>
          <article class="metric amber"><span>Low or empty</span><strong>{filamentLow}</strong><small>Material and colour groups below {healthyStockRolls} rolls’ worth</small></article>
          <article class="metric"><span>Estimated stock value</span><strong>{money(filamentValue)}</strong><small>At purchase cost</small></article>
        </section>
        <div class="toolbar">
          {#if filamentPurchase===null}
            <input placeholder="Find material, colour or supplier" aria-label="Find material, colour or supplier" bind:value={search}>
          {:else}
            <span>Showing one purchase</span><button onclick={()=>filamentPurchase=null}>Show all purchases</button>
          {/if}
        </div>
        <div class="filament-groups">
          {#each visibleFilament as group (group.key)}
            <section class="panel filament-stock-card" data-tone={filamentTone[stockLabel(group.lots)]}>
              <div class="section-head">
                <div><h2>{group.material} / {group.colour}</h2><p>{filamentKilograms(group.remaining)} estimated remaining</p></div>
                <div class="actions">
                  <span class="badge" data-tone={filamentTone[stockLabel(group.lots)]}>{stockLabel(group.lots)}</span>
                  <button class="primary purple" disabled={!group.lots.some(lot=>lot.remaining_grams>=1)} onclick={()=>recordStockUse(group)}>Use filament</button>
                  {#if group.lots.length===1}<button onclick={()=>editFilamentDetails(group.lots[0].expense_id)}>Edit filament details</button>{/if}
                  <button onclick={()=>buyFilamentAgain(group.lots[0])}>Buy again</button>
                </div>
              </div>
              <details><summary><span>Purchases and activity ({group.lots.length})</span></summary>
              {#each group.lots as lot (lot.expense_id)}
                {@const rates=filamentRates(lot.cents,lot.quantity,lot.spool_grams)}
                {@const events=filamentActivity.filter(event=>event.expense_id===lot.expense_id).sort((first,second)=>second.used_on.localeCompare(first.used_on)||second.id-first.id)}
                <div class="filament-lot">
                  <div class="filament-lot-top">
                    <div class="import-item">
                      {#if stockImages.get(lot.expense_id)}<img src={stockImages.get(lot.expense_id)} alt="" referrerpolicy="no-referrer" loading="lazy">{/if}
                      <div><strong>{lot.supplier}</strong><small>{date(lot.spent_on)} / {lot.quantity} x {filamentGrams(lot.spool_grams)} / {money(lot.cents)}{rates?' / '+money(rates.perKilo)+' per kg':''}</small></div>
                    </div>
                    <strong>{filamentKilograms(lot.remaining_grams)} <small>of {filamentKilograms(lot.bought_grams)}</small></strong>
                  </div>
                  <progress aria-label={'Estimated weight remaining for '+lot.supplier+' purchase on '+date(lot.spent_on)} max={lot.bought_grams} value={lot.remaining_grams}></progress>
                  <div class="actions">
                    <button class="primary purple" disabled={lot.remaining_grams<1} onclick={()=>recordMovement(lot,'Used')}>Record use</button>
                    <button disabled={lot.remaining_grams<1} onclick={()=>recordMovement(lot,'Waste')}>Record waste</button>
                    <button disabled={lot.manual_used_grams<=0} onclick={()=>recordMovement(lot,'Return')}>Return to stock</button>
                    {#if group.lots.length>1}<button onclick={()=>editFilamentDetails(lot.expense_id)}>Edit filament details</button>{/if}
                    <button onclick={()=>viewExpense(lot.expense_id)}>View expense</button>
                    <button class="danger" onclick={()=>{stockRemoval=lot;show('Remove filament from stock');}}>Remove from stock</button>
                  </div>
                  {#if events.length}
                    <details class="filament-history">
                      <summary><span>Activity ({events.length})</span></summary>
                      <ul>
                        {#each events as event (event.id)}
                          <li>
                            <span class="badge" data-tone={movementTone[event.kind]}>{event.kind==='Return'?'Returned to stock':event.kind}</span>
                            <strong>{filamentKilograms(event.grams)}</strong>
                            <span>{date(event.used_on)}</span>
                            {#if event.note}<span>{event.note}</span>{/if}
                          </li>
                        {/each}
                      </ul>
                    </details>
                  {/if}
                </div>
              {/each}
              </details>
            </section>
          {:else}<p class="empty">No purchases match this filter.</p>{/each}
        </div>
      {:else}
        <section class="panel">
          <div class="section-head">
            <div><h2>Start with a filament purchase</h2><p>Enter the roll count and weight per roll to track stock. You can also add a roll weight to an existing filament expense.</p></div>
          </div>
          <div class="actions padded"><button class="primary amber" onclick={()=>editExpense()}>Add filament purchase</button><button onclick={()=>go('Expenses')}>View expenses</button></div>
        </section>
      {/if}
      {#if retiredFilament.length}
        <section class="panel filament-untracked">
          <details class="filament-history">
            <summary><span>Removed from stock ({retiredFilament.length})</span></summary>
            <ul>
              {#each retiredFilament as lot (lot.expense_id)}
                <li>
                  <strong>{lot.material||'Unspecified material'} / {lot.colour||'Unspecified colour'}</strong>
                  <span>{lot.supplier} · {date(lot.spent_on)}</span>
                  <span>{filamentKilograms(lot.remaining_grams)} at removal</span>
                  <button onclick={()=>{stockRemoval=lot;show('Restore filament to stock');}}>Restore to stock</button>
                </li>
              {/each}
            </ul>
          </details>
        </section>
      {/if}
      {#if filamentUntracked.length}
        <section class="panel filament-untracked">
          <details class="filament-history">
            <summary><span>Purchases missing a roll weight ({filamentUntracked.length})</span></summary>
            <ul>
              {#each filamentUntracked as entry (entry.id)}
                <li><strong>{entry.supplier}</strong><span>{date(entry.spent_on)} / {money(entry.cents)}</span><button onclick={()=>editFilamentDetails(entry.id)}>Edit filament details</button><button onclick={()=>editExpense(entry)}>Add roll weight</button></li>
              {/each}
            </ul>
          </details>
        </section>
      {/if}
    {:else if page==='Printers'}
      {#if !ledger.printers.length}
        <section class="panel section-head">
          <div><h2>Add your workshop printers</h2><p>Two Snapmaker U1s, Bambu Lab P2S and A1 mini, and Anycubic Kobra X.</p></div>
          <button onclick={addFleet} disabled={busy}>Add my five printers</button>
        </section>
      {:else}
        <div class="cards catalogue">
          {#each ledger.printers as p (p.id)}
            <section class="product panel">
              <div class="product-photo">
                {#if p.photo&&photos[p.photo]}<img src={photos[p.photo]} alt={p.model}>{:else}<span class="photo-placeholder">Add a printer photo</span>{/if}
              </div>
              <div class="section-head">
                <div><h2>{p.name}</h2><p>{p.model}</p>
                  {#if p.build_volume}<small>Build volume {p.build_volume}</small>{/if}
                  {#if p.measured_watts}<small>Measured average {p.measured_watts} W</small>{/if}
                </div>
                <div class="actions">
                  {#if !p.photo&&p.printer_url}<button onclick={()=>{editPrinter(p);fetchPrinter();}}>Get photo</button>{/if}
                  <button onclick={()=>editPrinter(p)}>Edit</button>
                </div>
              </div>
            </section>
          {/each}
        </div>
      {/if}
    {:else if page==='About'}
      <section class="panel settings about">
        <div class="line"><h2>3DPrint Ledger</h2><strong>{appVersion?'v'+appVersion:'Development build'}</strong></div>
        <p>Workshop bookkeeping for 3D printing. Track orders, materials and print costs in a local SQLite ledger.</p>
        <a href={repository} target="_blank" rel="noopener noreferrer" onclick={openProject}>postmanpat-303 / 3DPrint_Ledger on GitHub ↗</a>
        <div class="line">
          <p>Enjoying Ledger? A coffee is always appreciated.</p>
          <a href="https://buymeacoffee.com/postmanpat" target="_blank" rel="noopener noreferrer" onclick={(event)=>openProject(event,true)}>☕ Buy me a coffee ↗</a>
        </div>
      </section>
      <section class="panel settings about">
        <h2>Credits</h2>
        <p>3DPrint Ledger is maintained by postmanpat-303. Thanks to the developers and contributors behind these projects.</p>
        <h3>Desktop and interface</h3>
        <p>Rust, Tauri, Svelte, TypeScript, Vite and Node.js. The interface uses Microsoft Edge WebView2 on Windows and WebKitGTK on Linux.</p>
        <h3>Storage and accounting</h3>
        <p>SQLite, SQLx, libsqlite3-sys, Tokio, Serde, serde_json, Chrono, UUID and csv.</p>
        <h3>Imports and utilities</h3>
        <p>fflate, reqwest, scraper, base64 and tempfile.</p>
        <h3>3D printing</h3>
        <p>Thanks to the 3MF Consortium for the 3MF specification and to the teams behind Snapmaker Orca, Bambu Studio and OrcaSlicer for the slicer formats Ledger reads. Local slicing uses your separately installed software.</p>
        <details>
          <summary>Dependency credits and versions</summary>
          <p>Includes build tools, indirect dependencies and platform-specific packages from the project lockfiles.</p>
          <input type="search" aria-label="Search dependencies" placeholder="Find a package" bind:value={creditSearch}>
          {#each [['Rust',credits.cargo],['JavaScript',credits.npm]] as group}
            <h3>{group[0]}</h3>
            <ul>{#each (group[1] as string[]).filter(pkg=>pkg.toLowerCase().includes(creditSearch.toLowerCase())) as pkg}<li>{pkg}</li>{:else}<li>No matching packages</li>{/each}</ul>
          {/each}
        </details>
      </section>
    {:else if page==='Settings'}
      <section class="panel settings">
        <h2>Version and updates</h2>
        <p>Installed version {appVersion||'unavailable'}</p>
        <div class="actions">
          <button onclick={checkForUpdate} disabled={updateBusy}>{updateBusy?'Checking GitHub…':'Check for updates'}</button>
          {#if update}<button class="primary" onclick={()=>openUpdateDownload(update!.tag)}>Download v{update.version}</button>{/if}
        </div>
        {#if updateStatus}<p role="status">{updateStatus}</p>{/if}
      </section>
      <section class="panel settings"><h2>Appearance</h2>
        <div class="theme-options">
          {#each themes as [id,name,base,secondary,accent]}
            <button type="button" aria-pressed={theme===id} onclick={()=>chooseTheme(id)}>
              <span aria-hidden="true" style:background={'linear-gradient(115deg,'+base+' 52%,'+secondary+' 52% 77%,'+accent+' 77%)'}></span>
              {name}
            </button>
          {/each}
        </div>
        <small>Saved on this computer. Press F11 to enter or leave full screen.</small>
      </section>
      <section class="panel settings">
        <h2>Electricity costing</h2>
        <label>Electricity rate (EUR/kWh) <input inputmode="decimal" bind:value={rateInput} disabled={busy}
          aria-invalid={Boolean(rateError)} oninput={()=>{rateError='';rateSaved=false;}}></label>
        <div><button disabled={busy} onclick={saveEnergyRate}>Save electricity rate</button></div>
        {#if rateError}<p class="feedback error" role="alert">{rateError}</p>{/if}
        {#if rateSaved}<p class="feedback success" role="status">Electricity rate saved.</p>{/if}
      </section>
      <section class="panel settings">
        <h2>Backups</h2><p>Use an existing NAS folder or mapped drive. The live ledger stays on this PC.</p>
        <label>Backup folder <input bind:value={folder} placeholder={'\\\\NAS\\Workshop\\Ledger'}></label>
        <div class="actions"><button disabled={nasBusy} onclick={()=>backup(false)}>Save folder</button><button class="primary" disabled={nasBusy||!ledger.settings.backup_folder} onclick={()=>backup(true)}>{nasBusy?'Working.':'Back up now'}</button></div>
        <p>Last success · {ledger.settings.backup_success?new Date(ledger.settings.backup_success).toLocaleString('en-IE'):'No backup yet'}</p>
        {#if ledger.settings.backup_error}<p class="error">{ledger.settings.backup_error}</p>{/if}
        <p>Runs daily while the ledger is open. An unavailable folder is retried in 15 minutes.</p>
      </section>
      <section class="panel settings"><h2>Restore a backup</h2><label>Full path to .ledger file <input bind:value={restorePath}></label><div><button disabled={!restorePath.trim()||nasBusy} onclick={()=>show('Restore backup')}>Review restore</button></div></section>
    {/if}
  </main>

  {#snippet photo(p:Product)}
    <div class="product-photo">
      {#if p.photo&&photos[p.photo]}
        <img src={photos[p.photo]} alt={p.name}>
      {:else}
        <span class="photo-placeholder">No photo</span>
      {/if}
    </div>
  {/snippet}
  {#snippet methodOptions()}{#each methods as m}<option>{m}</option>{/each}{/snippet}


  <dialog aria-labelledby="editor-title" bind:this={dialog} oncancel={event=>{event.preventDefault();if(!busy)close();}}>
    <form onsubmit={submit}>
      <div class="dialog-title"><h2 id="editor-title">{editor}</h2><button type="button" aria-label="Close" onclick={close} disabled={busy}>×</button></div>
      <div class="dialog-content">
        {#if editor==='Reseller'}
          <div class="fields">
            <label>Business <input required bind:value={reseller.business}></label>
            <label>Contact person <input required bind:value={reseller.person}></label>
            <label>Preferred payment <select bind:value={reseller.method}>{@render methodOptions()}</select></label>
            <label>Phone <input type="tel" bind:value={reseller.phone}></label>
            <label>Email <input type="email" bind:value={reseller.email}></label>
            <label>Address <input bind:value={reseller.address}></label>
          </div>
          <label>Notes <textarea bind:value={reseller.notes}></textarea></label>
          <fieldset><legend>Assigned products</legend>
            {#each ledger.products.filter(p=>!p.archived||p.id in assignments) as p}
              <div class="line assignment">
                <label class="check"><input type="checkbox" checked={p.id in assignments} onchange={event=>{if(event.currentTarget.checked)assignments[p.id]='';else delete assignments[p.id];}}>{p.name}{p.archived?' (archived)':''}</label>
                {#if p.id in assignments}<input aria-label={p.name+' agreed price in euro'} inputmode="decimal" placeholder={euro(p.price)} bind:value={assignments[p.id]}>{/if}
              </div>
            {:else}<p>Add products to your catalogue first.</p>{/each}
          </fieldset>
          {#if reseller.id}<label class="check"><input type="checkbox" bind:checked={reseller.archived}> Archive reseller</label>{/if}
        {:else if editor==='Printer'}
          <label>Product link <input type="url" bind:value={printer.printer_url} placeholder="Manufacturer product page"></label>
          <div class="actions"><button type="button" disabled={fetchingPrinter||!printer.printer_url.trim()} onclick={fetchPrinter}>{fetchingPrinter?'Loading preview...':'Get name and photo'}</button></div>
          {#if printerPreviewNotice}<p role="status">{printerPreviewNotice}</p>{/if}
          <div class="fields">
            <label>Printer name <input required bind:value={printer.name} placeholder="Snapmaker U1 #1"></label>
            <label>Model <input required bind:value={printer.model}></label>
            <label>Build volume (mm) <input bind:value={printer.build_volume} placeholder="Width x depth x height"></label>
            <label>Measured average power (W) <input type="number" min="1" max="100000" step="1" bind:value={printer.measured_watts}></label>
            <label>Purchase cost (EUR) <input inputmode="decimal" bind:value={printer.purchase}></label>
            <label>Hourly wear (EUR) <input inputmode="decimal" bind:value={printer.wear}></label>
          </div>
          {#if manufacturerSpecs}
            <details>
              <summary><span>Manufacturer specifications</span></summary>
              <div class="dialog-content">
                <dl class="printer-specs">
                  <dt>Build volume</dt><dd>{manufacturerSpecs.buildVolume} mm</dd>
                  <dt>Overall dimensions</dt><dd>{manufacturerSpecs.dimensions}</dd>
                  <dt>Weight</dt><dd>{manufacturerSpecs.weight}</dd>
                  <dt>Toolheads</dt><dd>{manufacturerSpecs.toolheads}</dd>
                  <dt>Standard nozzle</dt><dd>{manufacturerSpecs.nozzle}</dd>
                  <dt>Filament diameter</dt><dd>{manufacturerSpecs.filament}</dd>
                  <dt>Maximum temperatures</dt><dd>Nozzle {manufacturerSpecs.nozzleTemperature}, bed {manufacturerSpecs.bedTemperature}</dd>
                  <dt>Rated maximum input</dt><dd>{manufacturerSpecs.ratedInput}</dd>
                </dl>
                <p>Use a measured average from a typical print for electricity costing.</p>
                <div class="actions">
                  {#if !printer.build_volume.trim()}<button type="button" onclick={()=>{if(manufacturerSpecs)printer.build_volume=manufacturerSpecs.buildVolume;}}>Use rated build volume</button>{/if}
                  <a href={manufacturerSpecs.source} target="_blank" rel="noreferrer">Snapmaker specifications</a>
                </div>
              </div>
            </details>
          {/if}
          <label>Maintenance notes <textarea bind:value={printer.notes}></textarea></label>
          {#if file&&!removeFile}<div class="import-item"><img src={'data:'+file.mime+';base64,'+file.data} alt="Selected printer"></div>{/if}
          <label>Printer photo <input type="file" accept="image/jpeg,image/png,image/webp" onchange={upload}></label>
          {#if printer.photo}<label class="check"><input type="checkbox" bind:checked={removeFile}> Remove current photo</label>{/if}
        {:else if editor==='Product'}
          <label>Product name <input required bind:value={product.name} placeholder="Post Savings Box"></label>
          <label>Default price (€) <input required inputmode="decimal" bind:value={product.amount}></label>
          <label>Product photo <input type="file" accept="image/jpeg,image/png,image/webp" onchange={upload}></label>
          {#if product.photo}<label class="check"><input type="checkbox" bind:checked={removeFile}> Remove current photo</label>{/if}
          {#if product.id}<label class="check"><input type="checkbox" bind:checked={product.archived}> Archive product</label>{/if}
          <details>
          <summary><span>Optional print and costing details</span></summary>
          <fieldset>
            <legend>Print estimates and filament recipe</legend>
            <div class="fields">
              <label>Packaging (€ per item)<input inputmode="decimal" placeholder="0.00" bind:value={product.packaging}></label>
              <label>Labour (€ per item)<input inputmode="decimal" bind:value={product.labour}></label>
            </div>
            <div class="unit-cost" aria-live="polite">
              {#if !liveCost}
                <small>Enter euro amounts with up to two decimal places.</small>
              {:else}
                <div><span>Packaging + labour</span><strong>{money(liveCost.extras)}</strong></div>
                {#if liveCost.total!==null}
                  <div><span>Production cost per item</span><strong>{money(liveCost.total)}</strong></div>
                  {#if liveCost.profit!==null}
                    <div class:gain={liveCost.profit>0} class:loss={liveCost.profit<0}>
                      <span>{liveCost.profit<0?'Estimated loss':'Estimated profit'}</span>
                      <strong>{money(Math.abs(liveCost.profit))}{liveCost.margin!==null?' · '+liveCost.margin.toFixed(1)+'%':''}</strong>
                    </div>
                  {/if}
                {:else}
                  <small>Complete the filament and electricity estimates to see the full cost.</small>
                {/if}
              {/if}
            </div>
            <small>Blank allowances count as €0. They do not record expenses. The selected recipe material is used for costing.</small>
            {#if !plateSeconds}
              <label>Plate time in minutes, if entering manually
                <input type="number" min="1" max="144000" step="1" onchange={e=>{if(e.currentTarget.valueAsNumber>0)plateSeconds=e.currentTarget.valueAsNumber*60;}}>
              </label>
            {/if}
            <label>{readingSlice?'Reading sliced file...':'Import 3MF or G-code'} <input type="file" accept=".gcode,.3mf" disabled={readingSlice} onchange={importSlice}></label>
            {#if importedSlice}<p role="status">Read {importedSlice}{slicedSlots.length?' / review the weights below':''}.</p>{/if}
            {#if bedWarning}<p role="alert">The slicer flagged a high bed temperature for this filament. Check the profile before printing.</p>{/if}
            {#if sliceChoices.length}
              <label>Plate in {sliceFile?.name}
                <select bind:value={sliceChoice}>
                  <option value="">Choose a plate</option>
                  {#each sliceChoices as path}<option value={path}>{path}</option>{/each}
                </select>
              </label>
              <div><button type="button" disabled={!sliceChoice||readingSlice} onclick={()=>{if(sliceFile)loadSlice(sliceFile,sliceChoice);}}>Read selected plate</button></div>
            {/if}
            {#if plateSeconds}
              <div class="line"><strong>Estimated plate time</strong><span>{printDuration(plateSeconds)}</span></div>
              <div class="fields">
                <label>Printer <select bind:value={printPrinter}><option value={null}>Select a printer</option>{#each ledger.printers as p}<option value={p.id}>{p.name}</option>{/each}</select></label>
                <label>Identical items on plate <input required type="number" min="1" max="100000" step="1" bind:value={slicedCount}></label>
              </div>
              {#if energyEstimate}
                <div class="sale-total"><span>{energyEstimate.kWh.toFixed(3)} kWh per plate / {money(energyEstimate.plateCents)} per plate</span><strong>{money(energyEstimate.itemCents)} per item</strong></div>
              {:else}
                <p>For a cost estimate, select a printer with measured average watts and save your rate in Settings.</p>
              {/if}
              <div><button type="button" onclick={()=>plateSeconds=null}>Clear print estimate</button></div>
            {/if}
            <label>Recipe material <select bind:value={recipeMaterial}>{#each recipeMaterials as material}<option>{material}</option>{/each}</select></label>
            {#if beforeImport}
              <button type="button" disabled={readingSlice} onclick={discardImport}>Cancel import</button>
            {/if}
            {#if slicedSlots.length}
              <p>{recipeDraft.some(line=>line.material===recipeMaterial)?'Saving replaces the existing '+recipeMaterial+' colours and weights.':'Saving adds these colours to the '+recipeMaterial+' recipe.'} Match each used slot to its stock colour.</p>
              {#if !plateSeconds}<p>The slicer export did not include a readable print duration.</p>{/if}
              <div class="line"><strong>Plate weights · {filamentGrams(usedSlots.reduce((sum,slot)=>sum+slot.grams,0))} total</strong>{#if !plateSeconds}<label>Identical items on plate <input type="number" min="1" step="1" bind:value={slicedCount}></label>{/if}</div>
              {#if manualSlice}
                {#if navigator.userAgent.includes('Windows')}
                  <div class="line">
                    <label>Installed slicer <select disabled={readingSlice} bind:value={localSlicer}>
                      <option value="snapmaker">Snapmaker Orca</option><option value="bambu">Bambu Studio</option><option value="orca">OrcaSlicer</option>
                    </select></label>
                    <label>Plate number <input disabled={readingSlice} type="number" min="1" max="255" step="1" bind:value={localPlate}></label>
                    <button type="button" disabled={readingSlice||!Number.isInteger(localPlate)||localPlate<1||localPlate>255} onclick={sliceLocally}>{slicing?'Slicing…':'Calculate from project'}</button>
                  </div>
                {/if}
                <p>This project contains filament settings but no readable sliced weights. Enter grams from the slicer preview for one plate, leaving unused slots at zero. For automatic import, export the sliced plate as G-code or .gcode.3mf.</p>
              {/if}
              {#each slicedSlots as slot (slot.slot)}
                {@const item=importedLines.find(line=>line.slot===slot.slot)}
                {@const cost=item&&!incompatible?colourCost(item):null}
                <div class="line">
                  <span>{#if slot.swatch}<i class="slice-swatch" style:background={slot.swatch}></i>{/if} Slot {slot.slot}{slot.material?' / '+slot.material:''}</span>
                  <label>Stock colour <input disabled={readingSlice} list="stock-colours" maxlength="100" required={slot.grams>0} bind:value={slotColours[slot.slot]}></label>
                  <label>Plate grams <input required disabled={readingSlice} type="number" min="0" max="100000" step="any" bind:value={slot.grams}></label>
                  {#if item}<small>{item.grams} g per item{cost!==null?' · '+money(cost):''}</small>{/if}
                </div>
              {/each}
              {#if slicedMaterials.length>1}
                <p>Mixed materials detected. This product recipe uses one material per print.</p>
              {:else if slicedMaterials.some(material=>material!==recipeMaterial)}
                <p>Select the matching PETG or PLA recipe to use these weights.</p>
              {/if}
            {:else}
              {#each recipeDraft as line,index}
              {#if line.material===recipeMaterial}
                {@const costPerColour=colourCost(line)}
                <div class="line recipe-line">
                  {#if line.swatch}<i class="slice-swatch" style:background={line.swatch}></i>{/if}
                  <label>{line.slot?'Colour of slot '+line.slot:'Colour'} <input required maxlength="100" list="stock-colours" bind:value={line.colour}></label>
                  <label>Grams <input required inputmode="decimal" bind:value={line.grams}>
                    {#if costPerColour!==null}<small>{money(costPerColour)} per item</small>{/if}
                  </label>
                  <button type="button" onclick={()=>recipeDraft.splice(index,1)}>Remove</button>
                </div>
              {/if}
            {/each}
            {/if}
            {#if recipeFilamentCost!==null}
              <div class="sale-total">
                <span>Estimated filament · latest matching purchase prices</span>
                <strong>{money(recipeFilamentCost)} per item</strong>
              </div>
              {#if energyEstimate}
                <div class="sale-total"><span>Filament + electricity</span><strong>{money(recipeFilamentCost+energyEstimate.itemCents)} per item</strong></div>
              {/if}
            {:else if activeRecipe.some(line=>line.material===recipeMaterial)}
              <small>Match each recipe colour to a recorded filament purchase to estimate its cost.</small>
            {/if}
            <datalist id="stock-colours">
              {#each [...new Set(filamentStock.filter(lot=>lot.material?.toUpperCase()===recipeMaterial).flatMap(lot=>lot.colour?[lot.colour]:[]))] as colour}
                <option value={colour}></option>
              {/each}
            </datalist>
            {#if !slicedSlots.length}
            <div class="actions">
              <button type="button" onclick={()=>recipeDraft.push({material:recipeMaterial,colour:'',grams:''})}>Add colour</button>
              {#if !recipeDraft.some(line=>line.material===recipeMaterial)}
                <button type="button" onclick={loadTelefonRecipe}>Load Telefon example</button>
              {/if}
            </div>
            <p>Use the actual colour names in Filament. The Telefon example includes tower usage. Add the separate black base once weighed.</p>
            {/if}
          </fieldset>
          </details>
        {:else if editor==='Import Geeetech order'}
          <label>Paste the Geeetech order <textarea rows="7" bind:value={importText} onpaste={pasteGeeetech}></textarea></label>
          {#if geeetechOrder}
            <div class="fields">
              <label>Purchase date <input required type="date" bind:value={importDate}></label>
              <label>Order number (optional) <input maxlength="100" bind:value={importReference}></label>
              <label>Method <select bind:value={importMethod}>{@render methodOptions()}</select></label>
            </div>
            {#each geeetechOrder.lines as line}
              <div class="line">
                <div class="import-item">
                  {#if line.image}<img src={line.image} alt="" referrerpolicy="no-referrer">{/if}
                  <div><strong>{line.colour} {line.material}</strong><small>{line.quantity} x {filamentGrams(line.spool_grams)} / {line.title}</small></div>
                </div>
                <strong>{money(line.cents)}</strong>
              </div>
            {/each}
            <div class="sale-total"><span>{money(geeetechOrder.subtotal)} items + {money(geeetechOrder.shipping)} shipping</span><strong>{money(geeetechOrder.total)}</strong></div>
            <p>Line costs include a proportional share of shipping. Existing stock groups match by material and colour.</p>
          {:else if importText.trim()}
            <p role="status">Include the filament links, quantities, colours and the complete EUR order totals.</p>
          {/if}
        {:else if editor==='Remove filament from stock'&&stockRemoval}
          <p>Remove the {stockRemoval.colour||'unspecified colour'} {stockRemoval.material||'filament'} purchase from {stockRemoval.supplier} on {date(stockRemoval.spent_on)}?</p>
          <p>Its expense and usage history are kept. You can restore the purchase from Filament.</p>
        {:else if editor==='Reset filament stock'}
          <p>Remove all {filamentStock.length} tracked purchases from active stock to start a new stocktake?</p>
          <p>Expenses and usage history are kept. You can restore individual purchases from Filament.</p>
        {:else if editor==='Restore filament to stock'&&stockRemoval}
          <p>Restore {filamentKilograms(stockRemoval.remaining_grams)} of {stockRemoval.colour||'unspecified colour'} filament from {stockRemoval.supplier} to active stock?</p>
        {:else if editor==='Edit filament details'}
          <p>{filamentDetails.supplier} · {date(filamentDetails.spent_on)}</p>
          <label>Colour <input maxlength="100" bind:value={filamentDetails.colour} placeholder="Unspecified colour"></label>
          {#if !removeFile&&(file||stockImages.get(filamentDetails.id))}
            <img class="filament-photo-preview" alt="Filament preview"
              src={file?'data:'+file.mime+';base64,'+file.data:stockImages.get(filamentDetails.id)}
              referrerpolicy="no-referrer">
          {/if}
          <label>Filament image <input type="file" accept="image/jpeg,image/png,image/webp" onchange={upload}></label>
          {#if stockImages.get(filamentDetails.id)}
            <label class="check"><input type="checkbox" bind:checked={removeFile} onchange={()=>{if(removeFile)file=null;}}> Remove current image</label>
          {/if}
        {:else if editor==='Expense'}
          <div class="actions" role="group" aria-label="Supplier shortcuts">
            {#each ['Amazon.ie','Geeetech','AliExpress'] as supplier}
              <button type="button" class:primary={expense.supplier===supplier} aria-pressed={expense.supplier===supplier} onclick={()=>expense.supplier=supplier}>{supplier}</button>
            {/each}
          </div>
          <details open={expense.order_total!==null}>
            <summary><span>Link a supplier order</span></summary>
            <div class="dialog-content">
              <label>Paste the order summary <textarea bind:value={supplierSummary} placeholder="Include Grand Total, Order Total or Total Paid"></textarea></label>
              {#if supplierSummary.trim() && !parsedOrder}
                <p role="status">No final EUR total found. Enter the amount paid below to link the order manually.</p>
              {/if}
              {#if orderCandidate}
                <label class="check"><input type="checkbox" checked={expense.order_total===orderCandidate.total && (!orderCandidate.reference || expense.order_reference===orderCandidate.reference)} onchange={event=>linkSupplierOrder(event.currentTarget.checked)}> {parsedOrder?'Link this order and use':'Link using the entered total'} {money(orderCandidate.total)}</label>
              {/if}
              {#if expense.order_total!==null}
                <label>Order number (optional) <input maxlength="100" bind:value={expense.order_reference}></label>
                <div class="actions"><span>Linked order / {money(expense.order_total)}</span><button type="button" onclick={()=>linkSupplierOrder(false)}>Unlink</button></div>
              {/if}
            </div>
          </details>
          <div class="fields">
            <label>Supplier <input required bind:value={expense.supplier}></label>
            <label>Category <select bind:value={expense.category}>{#each categories as c}<option>{c}</option>{/each}</select></label>
            <label>{expense.category==='Filament'?'Final total paid (EUR)':'Amount (EUR)'} <input required inputmode="decimal" bind:value={expense.amount}></label>
            <label>{expense.category==='Filament'?'Rolls':'Quantity'} <input required type="number" min="1" step="1" bind:value={expense.quantity}></label>
            {#if expense.category==='Filament'}
              <label>Material <input bind:value={expense.material} list="filament-materials" placeholder="PETG"></label>
              <datalist id="filament-materials"><option value="PETG"></option><option value="PLA"></option><option value="ABS"></option><option value="ASA"></option><option value="TPU"></option></datalist>
              <label>Colour <input bind:value={expense.colour} placeholder="Cream"></label>
              <label>Filament per roll (g) <input type="number" min="1" max="100000" step="1" bind:value={expense.spool_grams} placeholder="1000"></label>
            {/if}
            <label>Date <input required type="date" bind:value={expense.spent_on}></label>
            <label>Method <select bind:value={expense.method}>{@render methodOptions()}</select></label>
          </div>
          <p>Use the amount you actually paid, including delivery and VAT after discounts.</p>
          {#if expense.category==='Filament'}
            {#if expenseRates}<div class="sale-total" aria-live="polite"><span>{money(expenseRates.perRoll)} per roll</span><strong>{money(expenseRates.perKilo)} per kg</strong></div>{/if}
          {/if}
          <label>Receipt photo or PDF <input type="file" accept="image/jpeg,image/png,image/webp,application/pdf" onchange={upload}></label>
          {#if expense.receipt}<label class="check"><input type="checkbox" bind:checked={removeFile}> Remove current receipt</label>{/if}
        {:else if editor==='New order'}
          <div class="fields">
            <label>Reseller <select bind:value={owner} onchange={()=>{quantities={};teamQuantities={};}}><option value={0} disabled>Select a reseller</option>{#each ledger.resellers.filter(r=>!r.archived) as r}<option value={r.id}>{r.business} · {r.person}</option>{/each}</select></label>
            <label>Order date <input required type="date" bind:value={orderDate}></label>
          </div>
          {#if owner}<div><button type="button" disabled={!ledger.orders.some(o=>o.reseller===owner)} onclick={repeat}>Repeat last order</button></div>{/if}
          <div class="cards">
            {#each catalogue as p}
              {@const countedByTeam = isSportTelefon(p.name)&&Object.values(teamQuantities[p.id]??{}).some(count=>(count??0)>0)}
              <article class="panel product">
                {@render photo(p)}
                <div class="section-head"><div><strong>{p.name}</strong><p>{money(p.price)}</p></div></div>
                <div class="stepper">
                  <button type="button" aria-label={'Remove one '+p.name} disabled={countedByTeam} onclick={()=>quantities[p.id]=Math.max(0,(quantities[p.id]||0)-1)}>-</button>
                  <input aria-label={p.name+' quantity'} type="number" min="0" max="100000" step="1" readonly={countedByTeam} bind:value={quantities[p.id]} placeholder="0">
                  <button type="button" aria-label={'Add one '+p.name} disabled={countedByTeam} onclick={()=>quantities[p.id]=Math.min(100000,(quantities[p.id]||0)+1)}>+</button>
                </div>
              </article>
            {:else}<p>{owner?'No active products are assigned to this reseller.':'Select a reseller to see their catalogue.'}</p>{/each}
          </div>
          {#each catalogue.filter(p=>isSportTelefon(p.name)) as p (p.id)}
          <details class="football-teams">
            <summary>Football teams · {p.name}</summary>
            <small>Team quantities update the box total automatically.</small>
            <div class="football-team-grid">
            {#each footballTeams as [team, colours] (team)}
              <label class="football-team">
                <span>{team}
                  <span class="team-colours" aria-label={colours.map(([colour])=>colour).join(', ')} role="img">
                    {#each colours as [colour, swatch] (colour)}
                      <span title={colour} style:background={swatch}></span>
                    {/each}
                  </span>
                </span>
                <input type="number" min="0" max="100000" step="1" placeholder="0"
                  value={teamQuantities[p.id]?.[team]??''}
                  oninput={event=>setTeamQuantity(p.id,team,event.currentTarget)}>
              </label>
            {/each}
            </div>
          </details>
          {/each}
          <label>Order notes <textarea rows="3" bind:value={orderNotes}></textarea></label>
          <label class="check"><input type="checkbox" bind:checked={direct}> Continue to sale confirmation</label>
        {:else if editor==='Edit order'&&target}
          <p>Order #{target.id} for {target.business}</p>
          <label>Order date <input required type="date" bind:value={orderDate}></label>
          {#each target.items as item (item.product)}
            <label>{item.name}
              <input required type="number" step="1" max="100000"
                min={Math.max(1,Object.values(item.teams??{}).reduce((sum,count)=>sum+count,0))}
                bind:value={quantities[item.product]}>
            </label>
          {/each}
          <label>Order notes <textarea rows="4" bind:value={orderNotes}></textarea></label>
        {:else if editor==='Delete order'&&target}
          <p>Delete order <strong>#{target.id}</strong> for <strong>{target.business}</strong> dated {date(target.ordered_on)}?</p>
          {#each target.items as item (item.product)}
            <p>{item.qty} × {item.name}</p>
          {/each}
          <p>This will permanently remove the order from the ledger.</p>
        {:else if editor==='Edit order notes'&&target}
          <p>Order #{target.id} for {target.business}</p>
          <label>Order notes <textarea rows="4" bind:value={orderNotes}></textarea></label>
        {:else if editor==='Mark as sold'&&target}
          <div class="sale-total"><span>{target.business} · Remaining balance</span><strong>{money(target.total-target.paid)}</strong></div>
          <div class="fields">
            <label>Sale date <input required type="date" bind:value={soldOn}></label>
            {#if fulfilled}<label>Fulfilment date <input required type="date" bind:value={fulfilledOn}></label>{/if}
          </div>
          {#if target.status!=='Fulfilled'}<label class="check"><input type="checkbox" bind:checked={fulfilled}> Mark remaining items fulfilled</label>{/if}
          <label class="check"><input type="checkbox" bind:checked={paid} disabled={target.total===target.paid}> Payment received</label>
          {#if paid}<div class="fields"><label>Payment date <input required type="date" bind:value={paidOn}></label><label>Method <select bind:value={method}>{@render methodOptions()}</select></label></div>{/if}
        {:else if editor==='Fulfil items'&&target}
          <label>Fulfilment date <input required type="date" bind:value={fulfilledOn}></label>
          {#each target.items.filter(i=>i.qty>i.fulfilled) as i}<label>{i.name} · {i.qty-i.fulfilled} remaining <input type="number" min="0" max={i.qty-i.fulfilled} step="1" bind:value={quantities[i.product]}></label>{/each}
        {:else if editor==='Record payment'}
          <div class="fields">
            <label>Reseller <select value={owner} onchange={event=>payer(Number(event.currentTarget.value))}><option value={0} disabled>Choose reseller</option>{#each ledger.resellers as r}<option value={r.id}>{r.business}</option>{/each}</select></label>
            <label>Date <input required type="date" bind:value={paidOn}></label>
            <label>Method <select bind:value={method}>{@render methodOptions()}</select></label>
          </div>
          <label class="check"><input type="checkbox" bind:checked={refund} onchange={()=>amounts={}}> Refund or reverse a receipt</label>
          <label>{refund?'Reason':'Note'} <input required={refund} bind:value={note}></label>
          <fieldset><legend>Allocate across orders</legend>
            {#each balances as o}<div class="line assignment"><label for={'allocation-'+o.id}>#{o.id} · {date(o.ordered_on)} · {money(refund?o.paid:o.total-o.paid)}</label><input id={'allocation-'+o.id} aria-label={'Order '+o.id+' allocation in euro'} placeholder="€0.00" inputmode="decimal" bind:value={amounts[o.id]}></div>
            {:else}<p>{owner?'No eligible order balances.':'Select a reseller to see their orders.'}</p>{/each}
          </fieldset>
        {:else if editor==='Use filament'}
          <h3>{stockUse.label}</h3>
          <label>Weight used (kg) <input required type="number" min="0.001" step="0.001" bind:value={stockUse.kilos}></label>
          <label>Date <input required type="date" bind:value={stockUse.used_on}></label>
        {:else if editor==='Record filament'&&movementLot}
          <div>
            <strong>{[movementLot.colour,movementLot.material].filter(Boolean).join(' ')||'Filament'}</strong>
            <p>{movementLot.supplier} / {date(movementLot.spent_on)} / {filamentKilograms(movementLot.remaining_grams)} estimated remaining</p>
          </div>
          <div class="fields">
            <label>Activity <select bind:value={movement.kind}>
              {#each filamentKinds as kind}<option value={kind}>{kind==='Used'?'Used in a print':kind==='Waste'?'Waste':'Return to stock'}</option>{/each}
            </select></label>
            <label>Date <input required type="date" min={movementLot.spent_on} bind:value={movement.used_on}></label>
            <label>Weight (kg) <input required type="number" min="0.001" max={movementLimit?movementLimit/1000:undefined} step="0.001" bind:value={movement.kilos}></label>
          </div>
          <p>{movement.kind==='Return'?'Maximum return':'Available to record'} {filamentKilograms(movementLimit)}.</p>
          <label>{movement.kind==='Return'?'Reason for return':'Note (optional)'} <input required={movement.kind==='Return'} bind:value={movement.note} maxlength="250"></label>
        {:else if editor==='Restore backup'}
          <p>Restore the ledger from <strong>{restorePath}</strong>?</p>
          <p>This replaces the current records and settings. A safety copy is saved first.</p>
        {/if}
        {#if error}<p class="feedback error" role="alert">{error}</p>{/if}
      </div>
      <div class="dialog-footer">
        {#if editor==='New order'}<strong>{money(total)}</strong>{/if}
        <button type="button" onclick={close} disabled={busy}>Cancel</button>
        <button class="primary" class:green={editor==='Mark as sold'} class:danger={['Delete order','Remove filament from stock','Reset filament stock'].includes(editor)} disabled={busy||(editor==='Product'&&(readingSlice||sliceChoices.length>0))||(editor==='New order'&&!chosen.length)||(editor==='Record filament'&&movementLimit===0)||(editor==='Import Geeetech order'&&!geeetechOrder)}>{busy?'Saving.':editor==='Product'&&slicedSlots.length?'Save imported recipe':editor==='Mark as sold'?'Confirm sale':editor==='Restore backup'?'Restore ledger':editor==='Delete order'?'Delete order':editor==='Remove filament from stock'?'Remove from stock':editor==='Reset filament stock'?'Reset stock':editor==='Restore filament to stock'?'Restore to stock':editor==='New order'?'Save order':editor==='Import Geeetech order'?'Save purchase':'Save'}</button>
      </div>
    </form>
  </dialog>
</div>

<style>
  .filament-photo-preview { width:128px; height:128px; object-fit:contain; border-radius:8px; background:var(--chip); }
  button.danger { color:var(--error); }
  button.primary.danger { color:#fff; background:#a02036; }
  .football-teams { padding:8px 12px; border:1px solid var(--border); border-radius:8px; }
  .football-team-grid { display:grid; grid-template-columns:repeat(auto-fit,minmax(min(240px,100%),1fr)); gap:4px 16px; }
  .dialog-content .football-team { gap:8px; }
  .football-teams summary { padding:4px 0; cursor:pointer; display:block; list-style:revert; }
  .football-team { display:grid; grid-template-columns:minmax(0,1fr) 80px; align-items:center; gap:8px; margin-top:6px; }
  .team-colours { display:inline-flex; gap:3px; margin-left:3px; vertical-align:middle; }
  .team-colours span { width:13px; height:13px; border:1px solid #8792a0; border-radius:3px; }
  .filament-metrics { margin-bottom:16px; }
  .filament-groups { display:grid; gap:12px; }
  .import-item { display:flex; align-items:center; gap:10px; min-width:0; }
  .import-item img { width:52px; height:52px; object-fit:contain; border-radius:6px; background:var(--chip); }
  .recipe-line { align-items:end; }
  .printer-specs { display:grid; grid-template-columns: minmax(0,1fr) minmax(0,1.5fr); gap:8px 14px; margin:0; }
  .printer-specs dt { color:var(--muted); }
  .printer-specs dd { margin:0; }
  .slice-swatch { display:inline-block; width:12px; height:12px; border:1px solid var(--muted); vertical-align:middle; }
  .recipe-line label { flex:1; min-width:0; }
  .filament-lot { display:grid; gap:8px; padding:12px 16px; border-top:1px solid var(--border); }
  .filament-lot-top { display:flex; flex-wrap:wrap; justify-content:space-between; gap:6px 12px; }
  .filament-lot-top > strong { font-variant-numeric:tabular-nums; }
  .filament-lot-top small { display:inline; font-weight:normal; }
  .filament-lot-top div small { display:block; }
  .filament-lot progress { width:100%; height:9px; accent-color:#208267; }
  .filament-stock-card { border-inline-start:4px solid #388b69; }
  .filament-stock-card[data-tone='amber'] { border-inline-start-color:#ac6d28; }
  .filament-stock-card[data-tone='red'] { border-inline-start-color:#b94456; }
  .filament-history summary { display:block; padding:4px 0; }
  .filament-history summary span:first-child::before { content:'+'; }
  .filament-history[open] summary span:first-child::before { content:'-'; }
  .filament-history ul { margin:4px 0; padding:0; list-style:none; }
  .filament-history li { display:flex; flex-wrap:wrap; align-items:center; gap:6px 12px; padding:6px 0; }
  .filament-history li span { overflow-wrap:anywhere; }
  .filament-untracked { margin-top:12px; padding:10px 16px; }
  @media(max-width:1020px) { .filament-metrics { grid-template-columns:repeat(2,minmax(0,1fr)); } }
</style>

