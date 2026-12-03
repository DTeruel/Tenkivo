<script lang="ts">
  import type { Snippet } from 'svelte';
  import { onDestroy } from 'svelte';
  let { label, children }: { label:string; children:Snippet } = $props();
  let trigger:HTMLButtonElement, panel:HTMLDivElement, opened=$state(false);
  let timer:ReturnType<typeof setTimeout>;
  function close(){
    clearTimeout(timer);
    panel?.querySelectorAll<HTMLElement>('[popover]:popover-open').forEach(child=>child.hidePopover());
    panel?.hidePopover();
    opened=false;
  }
  function show(){
    clearTimeout(timer);
    if(panel.matches(':popover-open'))return;
    const parent=trigger.closest('.flyout-panel,.app-menu');
    parent?.querySelectorAll<HTMLElement>(':scope > .flyout > [popover]:popover-open').forEach(child=>child.hidePopover());
    panel.showPopover();opened=true;
    const row=trigger.getBoundingClientRect(),box=panel.getBoundingClientRect();
    const right=parent?.getBoundingClientRect().right??row.right;
    const left=parent?.getBoundingClientRect().left??row.left;
    panel.style.left=Math.max(4,Math.min(innerWidth-box.width-4,right+box.width<=innerWidth-4?right-1:left-box.width+1))+'px';
    panel.style.top=Math.max(4,Math.min(row.top,innerHeight-box.height-4))+'px';
  }
  onDestroy(()=>clearTimeout(timer));
</script>
<div role="group" class="flyout" onpointerenter={()=>clearTimeout(timer)} onpointerleave={()=>{timer=setTimeout(close,220);}}
  onfocusout={e=>{if(e.relatedTarget instanceof Node && !e.currentTarget.contains(e.relatedTarget))close();}}>
  <button bind:this={trigger} class="flyout-trigger" aria-expanded={opened} onpointerenter={e=>{if(e.pointerType==='mouse')show();}}
    onclick={show} onkeydown={e=>{if(e.key==='ArrowRight'){e.preventDefault();show();panel.querySelector<HTMLElement>('button:not(:disabled),input:not(:disabled)')?.focus();}}}>{label}<span aria-hidden="true">›</span></button>
  <div role="group" aria-label={label} bind:this={panel} popover="manual" class="flyout-panel" ontoggle={()=>{opened=panel.matches(':popover-open');if(!opened)close();}}
    onkeydown={e=>{if(e.key==='ArrowLeft'||e.key==='Escape'){e.preventDefault();e.stopPropagation();close();trigger.focus();}}}>
    {@render children()}
  </div>
</div>
