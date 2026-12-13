<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { isTauri } from '@tauri-apps/api/core';
  const win=isTauri()?getCurrentWindow():null;
  let full=$state(true);
  let maximised=$state(false);
  async function sync(){
    if(!win)return;
    full=await win.isFullscreen();
    maximised=await win.isMaximized();
  }
  async function toggleFull(){
    if(!win)return;
    await win.setFullscreen(!(await win.isFullscreen()));
    await sync();
  }
  async function resize(){
    if(!win)return;
    if(await win.isFullscreen())return toggleFull();
    await win.toggleMaximize();
    await sync();
  }
  onMount(()=>{
    sync();
    const listener=win?.onResized(sync);
    return ()=>{listener?.then(stop=>stop());};
  });
  function keyboard(event:KeyboardEvent){
    if(win&&event.key==='F11'){
      event.preventDefault();
      if(!event.repeat)toggleFull();
    }
  }
</script>

<svelte:window onkeydown={keyboard}/>
<div class="window-bar">
  <div data-tauri-drag-region class="window-title">3DPrint Ledger</div>
  {#if win}
    <button title={full?'Exit full screen (F11)':'Full screen (F11)'} onclick={toggleFull}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d={full?'M1 5h4V1m6 0v4h4M1 11h4v4m6 0v-4h4':'M1 6V1h5m4 0h5v5M1 10v5h5m4 0h5v-5'}/></svg>
    </button>
    <button title="Minimise" onclick={()=>win.minimize()}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 8h12"/></svg></button>
    <button title={full||maximised?'Restore window':'Maximise'} onclick={resize}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d={full||maximised?'M2 5h9v9H2zM5 5V2h9v9h-3':'M2 2h12v12H2z'}/></svg>
    </button>
    <button title="Close" onclick={()=>win.close()}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 2l12 12M14 2L2 14"/></svg></button>
  {/if}
</div>
