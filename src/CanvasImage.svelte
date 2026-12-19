<script lang="ts">
  import {queuePreview} from './imagePreview';
  import type {ImageCrop} from './model';

  let {src,name,crop,draft,onCrop,zoom=1,rotation=0,printing=false}:{
    src:string|(()=>Promise<string>);name:string;crop?:ImageCrop;draft?:ImageCrop;
    onCrop?:(crop:ImageCrop)=>void;zoom?:number;rotation?:number;printing?:boolean;
  }=$props();
  let image=$state<HTMLImageElement>();
  let ratio=$state(0);
  let region=$derived(draft?undefined:crop);
  let surface:HTMLDivElement;
  let displayWidth=$state(0),displayHeight=$state(0),preview=$state('');
  let failed=$state(false);
  const edge=$derived.by(()=>{
    if(!displayWidth || !displayHeight)return 0;
    const size=Math.max(displayWidth/(region?.width??1),displayHeight/(region?.height??1))*zoom*(window.devicePixelRatio || 1);
    return Math.max(128,Math.min(2048,2**Math.ceil(Math.log2(size))));
  });
  let ownedUrl='';
  function release(){if(ownedUrl)URL.revokeObjectURL(ownedUrl);ownedUrl='';}
  $effect(()=>{
    preview=printing && typeof src==='string'?src:'';
    if(!printing && src)ratio=0;
    failed=false;
    return release;
  });
  $effect(()=>{
    const source=src,size=edge;
    if(printing || !size)return;
    const controller=new AbortController();
    const timer=setTimeout(()=>{
      void queuePreview(typeof source==='string'?async()=>source:source,size,controller.signal).then(result=>{
        if(controller.signal.aborted || !result)return;
        release();
        preview=typeof result==='string'?result:(ownedUrl=URL.createObjectURL(result));
        failed=false;
      }).catch(()=>{if(!controller.signal.aborted)failed=true;});
    },60);
    return ()=>{clearTimeout(timer);controller.abort();};
  });
  let drag:{id:number;x:number;y:number;crop:ImageCrop;handle:string}|undefined;
  const handles=['nw','ne','sw','se'];

  function readRatio(){
    ratio=image?.naturalWidth && image.naturalHeight ? image.naturalWidth/image.naturalHeight : 0;
  }

  function start(e:PointerEvent,handle:string){
    if(e.button!==0 || !draft)return;
    e.stopPropagation();
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag={id:e.pointerId,x:e.clientX,y:e.clientY,crop:{...draft},handle};
  }

  function move(e:PointerEvent){
    if(!drag || drag.id!==e.pointerId)return;
    const angle=rotation*Math.PI/180;
    const x=e.clientX-drag.x,y=e.clientY-drag.y;
    const dx=(x*Math.cos(angle)+y*Math.sin(angle))/(zoom*surface.offsetWidth);
    const dy=(-x*Math.sin(angle)+y*Math.cos(angle))/(zoom*surface.offsetHeight);
    const c=drag.crop, handle=drag.handle;
    const clamp=(value:number,min:number,max:number)=>Math.max(min,Math.min(max,value));
    if(handle==='move'){
      onCrop?.({...c,x:clamp(c.x+dx,0,1-c.width),y:clamp(c.y+dy,0,1-c.height)});
      return;
    }
    const right=c.x+c.width,bottom=c.y+c.height;
    const left=handle.includes('w')?clamp(c.x+dx,0,right-.02):c.x;
    const top=handle.includes('n')?clamp(c.y+dy,0,bottom-.02):c.y;
    onCrop?.({x:left,y:top,
      width:(handle.includes('e')?clamp(right+dx,c.x+.02,1):right)-left,
      height:(handle.includes('s')?clamp(bottom+dy,c.y+.02,1):bottom)-top});
  }

  function stop(e:PointerEvent){if(drag?.id===e.pointerId)drag=undefined;}
</script>

<div class="image-content" class:cropping={!!draft}>
  <div class="image-surface" class:fit={!!ratio && !!(draft || region)}
    style:--ratio={ratio*(region?.width??1)/(region?.height??1)}
    bind:this={surface} bind:clientWidth={displayWidth} bind:clientHeight={displayHeight}>
    {#if preview}<img bind:this={image} src={preview} decoding="async" alt={name} draggable="false" onload={readRatio} onerror={readRatio}
      class:region={!!region && !!ratio}
      style:--image-width={region?100/region.width+'%':undefined}
      style:--image-height={region?100/region.height+'%':undefined}
      style:--image-left={region?-100*region.x/region.width+'%':undefined}
      style:--image-top={region?-100*region.y/region.height+'%':undefined}/>
    {:else if failed}<small>Image unavailable</small>{/if}
    {#if draft && ratio}
      <div class="crop-outline" style:left={draft.x*100+'%'} style:top={draft.y*100+'%'}
        style:width={draft.width*100+'%'} style:height={draft.height*100+'%'}>
        <button class="crop-move" type="button" aria-label="Move crop area"
          onpointerdown={e=>start(e,'move')} onpointermove={move} onlostpointercapture={stop}></button>
        {#each handles as handle}
          <button class={'crop-corner '+handle} type="button" aria-label={'Resize crop '+handle}
            onpointerdown={e=>start(e,handle)} onpointermove={move} onlostpointercapture={stop}></button>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .image-content {position:relative;flex:1;min-height:0;width:100%;overflow:hidden;container-type:size;display:grid;place-items:center}
  .image-surface {position:relative;overflow:hidden;width:100%;height:100%}
  .image-surface.fit {width:min(100%,calc(100cqh * var(--ratio)));height:auto;aspect-ratio:var(--ratio)}
  .image-surface img {position:absolute;inset:0;width:100%;height:100%;object-fit:cover}
  .image-surface.fit img {object-fit:fill}
  .image-surface img.region {left:var(--image-left);top:var(--image-top);width:var(--image-width);height:var(--image-height)}
  .crop-outline {position:absolute;border:1px solid white;box-shadow:0 0 0 200vmax #0009}
  .crop-move,.crop-corner {position:absolute;padding:0;touch-action:none}
  .crop-move {inset:0;width:100%;height:100%;border:0;background:transparent;cursor:move}
  .crop-move:hover {background:transparent}
  .crop-corner {width:14px;height:14px;border:1px solid #222;border-radius:3px;background:white}
  .nw {top:0;left:0;cursor:nwse-resize}
  .ne {top:0;right:0;left:auto;cursor:nesw-resize}
  .sw {top:auto;bottom:0;left:0;cursor:nesw-resize}
  .se {top:auto;bottom:0;right:0;left:auto;cursor:nwse-resize}
  .cropping {background:#151515}
</style>
