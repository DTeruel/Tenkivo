<script lang="ts">
  import {materializeAttachment} from './sharedAttachment';
  import {renderMarkdown} from './markdown';
  import {connectionPath,portPosition} from "./connections";
  import TablePreview from './TablePreview.svelte';
  import DrawingStroke from "./DrawingStroke.svelte";
  import CanvasImage from './CanvasImage.svelte';
  import {queuePreview} from './imagePreview';
  import './export.css';
  import {tick} from 'svelte';
  import {invoke} from './diagnostics.svelte';
  import {isTauri} from '@tauri-apps/api/core';
  import {save} from './diagnostics.svelte';
  import {frameHeaderText,defaultCatalog,textParts,webAddress,type Page,type Project,type Destination} from './model';
  import {layout,subpageRows,width,height,type Sheet} from './print-layout';
  let {project,path,repo,theme,pageTags,convert,ensureSaved,archiveDocument,notify}:{
    project:Project;path:string;repo?:string;theme:string;pageTags:Map<string,string[]>;convert:(paths:string[])=>Promise<void>;ensureSaved:()=>Promise<boolean>;archiveDocument:()=>Promise<string>;notify:(message:string,destination?:string)=>void
  }=$props();
  let dialog:HTMLDialogElement, printRoot:HTMLDivElement;
  let printing=$state(false),shown=$state(false),single=$state(''),mode=$state('pdf'),tile=$state(false);
  let includeSubpages=$state(false),useAppBackground=$state(false);
  let excludedSubpages=$state.raw(new Set<string>());
  const descendants=$derived(single?subpageRows(project.pages,single):[]);
  const selectedSubpages=$derived(new Set(includeSubpages
    ? descendants.filter(({p})=>!excludedSubpages.has(p.id)).map(({p})=>p.id)
    : []));
  let cursor=$state(0),error=$state(''),busy=$state(false),images=$state<Record<string,string>>({}),loading=$state(false),generation=0;
  const plan=$derived.by(()=>{try{return {sheets:shown && mode==='pdf'?layout(project,single,tile,selectedSubpages):[],error:''};}
    catch(e){return {sheets:[] as Sheet[],error:String(e)};}});
  const sheets=$derived(plan.sheets);
  let imageLoad:AbortController|undefined;
  const imageUrls=new Set<string>();
  function clearImages(){
    imageLoad?.abort();
    for(const url of imageUrls)URL.revokeObjectURL(url);
    imageUrls.clear();images={};
  }
  const links=$derived.by(()=>{
    const files=new Map<string,Set<string>>();
    for(const page of [...project.pages,...project.trash??[],...(project.pageHistory??[]).map(v=>v.page)])for(const o of page.items){
      if(!o.attachment || o.attachment.local)continue;
      const places=files.get(o.attachment.path)??new Set();places.add(page.name);files.set(o.attachment.path,places);
    }
    return [...files];
  });
  function sheetFor(d:Destination){if(d.url)return webAddress(d.url)?.href;const index=sheets.findIndex(s=>s.page?.id===d.pageId && (!d.itemId || s.items.some(o=>o.id===d.itemId)));return index<0?undefined:'#pdf-sheet-'+index;}
  export function show(p?:Page){
    single=p?.id??'';includeSubpages=false;excludedSubpages=new Set();useAppBackground=false;cursor=0;mode='pdf';tile=false;error='';shown=true;dialog.showModal();void loadImages();
  }
  function imageKey(item:Sheet['items'][number]){
    return item.source??(item.attachment?JSON.stringify(item.attachment):'');
  }
  async function loadImages(){
    const token=++generation;
    clearImages();
    const controller=new AbortController();
    imageLoad=controller;
    loading=true;
    const sources:Record<string,string>={};
    const requests=new Map<string,{item:Sheet['items'][number];edge:number}>();
    for(const sheet of sheets){
      for(const item of sheet.items){
        if(item.kind!=='Image')continue;
        const key=imageKey(item);
        if(!key)continue;
        // Limit originals to the resolution their placement on A4 can use.
        const width=item.w/(item.imageCrop?.width??1);
        const height=item.h/(item.imageCrop?.height??1);
        const edge=Math.max(128,Math.min(3072,Math.ceil(Math.max(width,height)*sheet.scale*3)));
        if(edge>(requests.get(key)?.edge??0))requests.set(key,{item,edge});
      }
    }
    for(const [key,{item,edge}] of requests){
      if(controller.signal.aborted || token!==generation)return;
      try{
        const result=await queuePreview(async()=>{
          if(item.source)return item.source;
          const attachment=await materializeAttachment({...item.attachment!},repo);
          if(controller.signal.aborted)return '';
          return invoke<string>('attachment_image',{project:path,attachment});
        },edge,controller.signal);
        if(controller.signal.aborted || token!==generation)return;
        if(result instanceof Blob){
          const url=URL.createObjectURL(result);
          imageUrls.add(url);
          sources[key]=url;
        }else sources[key]=result??'';
      }catch{sources[key]='';}
    }
    if(token===generation){images=sources;loading=false;}
  }
  function close(){generation++;shown=false;printing=false;clearImages();dialog.close();}
  async function refreshPreview(){
    const token=++generation;
    cursor=0;error='';loading=true;
    await tick();
    if(token!==generation)return;
    if(mode==='pdf')await loadImages();
    else{loading=false;clearImages();}
  }
  function selectSubpage(id:string,selected:boolean){
    const excluded=new Set(excludedSubpages);
    if(selected)excluded.delete(id);
    else excluded.add(id);
    excludedSubpages=excluded;
    void refreshPreview();
  }
  function selectAllSubpages(selected:boolean){
    excludedSubpages=new Set(selected?[]:descendants.map(({p})=>p.id));
    void refreshPreview();
  }
  async function localize(paths:string[]){
    if(busy)return;busy=true;error='';
    try{await convert(paths);}
    catch(e){error=String(e);}finally{busy=false;}
  }
  async function run(){
    busy=true;error='';
    try{
      const label=(single?project.pages.find(p=>p.id===single)?.name:project.name)??'Project';
      const name=label.replace(/[<>:"/\\|?*\x00-\x1F]/g,'_').trim()||'Project';
      if(mode==='zip'){
        if(!path && !await ensureSaved())throw Error('Save the project first to create its package.');
        const destination=await save({defaultPath:name+'.zip',filters:[{name:'Project archive',extensions:['zip']}]});
        if(!destination)return;
        await invoke('export_zip',{project:path,destination,document:await archiveDocument()});
      }else{
        const windows=isTauri() && navigator.userAgent.includes('Windows');
        const destination=windows?await save({defaultPath:name+'.pdf',filters:[{name:'PDF document',extensions:['pdf']}]}):'';
        if(destination===null)return;
        printing=true;
        // Image components and text fitting need a final layout before native pagination.
        await tick();
        await document.fonts.ready;
        const decoded=await Promise.allSettled([...printRoot.querySelectorAll('img')].map(image=>image.decode()));
        if(decoded.some(result=>result.status==='rejected'))throw Error('One or more images could not be decoded for the PDF.');
        await new Promise<void>(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve())));
        await tick();
        if(windows){
          await invoke('export_pdf',{destination});
          notify('PDF exported',destination);close();return;
        }else if(isTauri()){await invoke('export_pdf',{destination:''});return;}
        else{window.print();return;}
      }
      notify('Project archive exported');close();
    }catch(e){error=String(e);printing=false;}finally{busy=false;}
  }
</script>

<svelte:window onafterprint={()=>{printing=false;}}/>

{#snippet sheet(s:Sheet,n:number,print:boolean)}
  <section class="pdf-paper" class:use-app-background={useAppBackground} data-theme={theme} id={print?'pdf-sheet-'+n:undefined}>
    <div class="pdf-kicker">{project.name}</div>
    <h1>{s.page?.name??'Contents'}</h1>
    {#if s.index}
      <div class="pdf-index">{#each s.index as p}<a href={sheetFor({pageId:p.id})}><span>{p.name}</span><span>{sheets.findIndex(v=>v.page===p)+1}</span></a>{/each}</div>
    {:else}
      <div class="pdf-window" style:width={width+'px'} style:height={height+'px'}>
        <div class="pdf-world" style:zoom={s.scale} style:width={width/s.scale+'px'} style:height={height/s.scale+'px'}>
          <svg class="pdf-connections" width={width/s.scale} height={height/s.scale} viewBox={s.x+' '+s.y+' '+width/s.scale+' '+height/s.scale} aria-hidden="true">
            <defs><marker id={'pdf-arrow-'+n+'-'+print} viewBox="0 0 10 10" refX="9" refY="5" markerWidth="5" markerHeight="5" orient="auto"><path d="M0 0L10 5L0 10Z" fill="var(--pdf-connection, #485d77)"/></marker></defs>
            {#each s.page?.connections??[] as edge}
              {@const from=s.items.find(o=>o.id===edge.from.objectId)}
              {@const to=s.items.find(o=>o.id===edge.to.objectId)}
              {#if from && to}<path d={connectionPath(portPosition(from,edge.from.side),portPosition(to,edge.to.side))} fill="none" stroke="var(--pdf-connection, #485d77)" stroke-width="2" marker-end={'url(#pdf-arrow-'+n+'-'+print+')'}/>{/if}
            {/each}
          </svg>
          {#each s.items as o}
            {@const tags=o.inheritDepartment?(pageTags.get(s.page?.id??'')??[]):o.departments??[o.department]}
            {@const tagEntries=tags.flatMap(id=>(project.catalog??defaultCatalog).filter(tag=>tag.id===id))}
            {@const headerColor=o.kind==='Frame'?(o.frameBackground??'#808080'):o.backgroundColor}
            {@const src=o.kind==='Image'?images[imageKey(o)]:undefined}
            {@const dest=o.link??(o.target?{pageId:o.target}:undefined)}
            {@const cover=o.kind==='Page link'?project.pages.find(page=>page.id===dest?.pageId)?.coverImage:undefined}
            <div class="pdf-object" class:drawing-object={!!o.drawing} class:image-mat={o.kind==='Image' && o.showTitle===false && !!headerColor} class:frame={o.kind==='Frame'} style:left={o.x-s.x+'px'} style:top={o.y-s.y+'px'} style:width={o.w+'px'} style:height={o.h+'px'}  style:--card-color={headerColor} style:--card-text={headerColor && frameHeaderText(headerColor)} style:transform={'rotate('+(o.rotation??0)+'deg)'}>
              {#if o.kind==='Image' && src}<CanvasImage printing {src} name={o.name} crop={o.imageCrop}/>{/if}
              {#if o.drawing}<DrawingStroke drawing={o.drawing}/>
              {:else if o.kind==='Image' && o.showTitle===false}
                {#if dest && sheetFor(dest)}<a class="pdf-image-link" href={sheetFor(dest)} aria-label={o.name}></a>{/if}
              {:else}<strong><span class="caption-title">{#if o.kind==='Frame'}<span aria-hidden="true">▣ </span>{/if}{#if dest && sheetFor(dest)}<a href={sheetFor(dest)}>{o.name}</a>{:else if o.url}<a href={o.url}>{o.name}</a>{:else}{o.name}{/if}</span>{#if tagEntries.length}<span class="page-tags" aria-label={tagEntries.map(tag=>tag.name).join(', ')}>{#each tagEntries as tag}<i style:background={tag.color}></i>{/each}</span>{/if}</strong>{/if}
              {#if cover}<img class="page-link-image" src={cover} alt=""/>{/if}
              {#if tagEntries.length && (o.drawing || o.kind==='Image' && o.showTitle===false)}<span class="page-tags floating-tags" aria-label={tagEntries.map(tag=>tag.name).join(', ')}>{#each tagEntries as tag}<i style:background={tag.color}></i>{/each}</span>{/if}
              {#if o.kind==='Table' && o.tableRows}<div class="table-preview"><TablePreview rows={o.tableRows}/></div>{/if}
              {#if o.kind==='Note' && o.markdown}<div class="markdown-preview" style:font-size={o.size+'px'}>{@html renderMarkdown(o.body)}</div>
              {:else if o.kind==='Note'}<div class="pdf-text" use:fitNote={{active:!!o.autoFit,size:o.size}} style:font-size={o.size+'px'}>{#each textParts(o) as part}<span style={part.css}>{#if part.to && sheetFor(part.to)}<a href={sheetFor(part.to)}>{part.text}</a>{:else}{part.text}{/if}</span>{/each}</div>
              {:else if o.url}<small>{o.url}</small><small>{o.body}</small>
              {:else if o.kind==='Attachment'}<small>{o.attachment?.folder?'Folder':'File'} · {o.attachment?.path.split(/[\\/]/).at(-1)}</small>
              {/if}
              {#if o.kind==='Image' && !src && !loading}<small>Image unavailable</small>{/if}
            </div>
          {/each}
        </div>
      </div>
    {/if}
    <div class="pdf-foot"><span>{s.page?'Canvas':'Project index'}</span><span>{n+1} / {sheets.length}</span></div>
  </section>
{/snippet}

<script module lang="ts">
  function fitNote(node:HTMLElement,config:{active:boolean;size:number}){
    function measure(){if(!config.active)return;let lo=1,hi=Math.ceil(config.size);while(lo<hi){
      const mid=Math.ceil((lo+hi)/2);node.style.fontSize=mid+'px';if(node.scrollHeight<=node.clientHeight+1 && node.scrollWidth<=node.clientWidth+1)lo=mid;else hi=mid-1;
    }node.style.fontSize=lo+'px';}
    const observer=new ResizeObserver(measure);observer.observe(node);return {destroy(){observer.disconnect();}};
  }
</script>
<dialog class="export-dialog" bind:this={dialog} oncancel={e=>{e.preventDefault();if(!busy)close();}}>
  <h2>{single?'Export page as PDF':'Export project'}</h2>
  {#if !single}<label>Format<select bind:value={mode} disabled={busy} onchange={refreshPreview}><option value="pdf">PDF document</option>{#if isTauri()}<option value="zip">Project archive (.zip)</option>{/if}</select></label>{/if}
  {#if mode==='pdf'}
    <label>Page layout<select bind:value={tile} disabled={busy} onchange={refreshPreview}><option value={false}>Fit canvas on one A4 sheet</option><option value={true}>Tile at original scale across A4 sheets</option></select></label>
    <label class="export-check"><input type="checkbox" bind:checked={useAppBackground} disabled={busy}/> Use app background color</label>
    {#if descendants.length}
      <label class="export-check"><input type="checkbox" bind:checked={includeSubpages} disabled={busy} onchange={refreshPreview}/> Include subpages</label>
    {/if}
    {#if includeSubpages && descendants.length}
      <fieldset class="export-subpages" disabled={busy}>
        <legend>Subpages to export</legend>
        <label class="export-check export-subpages-all">
          <input type="checkbox" checked={selectedSubpages.size===descendants.length}
            indeterminate={selectedSubpages.size>0 && selectedSubpages.size<descendants.length}
            onchange={event=>selectAllSubpages(event.currentTarget.checked)}/>
          Select all <small>{selectedSubpages.size} / {descendants.length}</small>
        </label>
        <div class="export-subpages-list">
          {#each descendants as {p,depth} (p.id)}
            <label class="export-check" style:padding-inline-start={Math.min(depth,8)*14+'px'}>
              <input type="checkbox" checked={selectedSubpages.has(p.id)}
                onchange={event=>selectSubpage(p.id,event.currentTarget.checked)}/>
              <span>{p.name}</span>{#if p.folder}<small>Folder</small>{/if}
            </label>
          {/each}
        </div>
      </fieldset>
    {/if}
    {#if sheets[cursor]}<div class="pdf-preview">{@render sheet(sheets[cursor],cursor,false)}</div>
    <div class="preview-nav"><button disabled={cursor===0} onclick={()=>cursor--}>Previous</button><span>{cursor+1} / {sheets.length}</span><button disabled={cursor>=sheets.length-1} onclick={()=>cursor++}>Next</button></div>{/if}
    {#if loading}<p>Loading project images…</p>{/if}
  {:else}
    <p>The archive includes the project and its assets folder.</p>
    {#if links.length}<h3>External local paths ({links.length})</h3><p>These files or folders may be unavailable on another computer. Converting copies them into the project and saves the updated references. You can also export with the original paths.</p>
      <button disabled={busy} onclick={()=>localize(links.map(([file])=>file))}>Convert all to local</button>
      <ul>{#each links as [file,places]}<li><div><strong>{file}</strong><small>{[...places].join(' · ')}</small></div><button disabled={busy} onclick={()=>localize([file])}>Convert to local</button></li>{/each}</ul>
    {:else}<p>No external file references.</p>{/if}
  {/if}
  {#if mode==='zip' && [...project.pages,...project.trash??[],...(project.pageHistory??[]).map(v=>v.page)].some(p=>p.items.some(o=>o.attachment?.path.toLowerCase().endsWith('.lnk')))}<p>Windows shortcuts keep their original targets when copied.</p>{/if}
  {#if error || plan.error}<p role="alert">{error || plan.error}</p>{/if}
  <div class="dialog-actions export-actions"><button disabled={busy} onclick={close}>Cancel</button><button disabled={busy || (mode==='pdf' && (loading || !sheets.length))} onclick={run}>{busy?'Working…':mode==='zip'?'Export ZIP':'Export PDF'}</button></div>
</dialog>
<div class="print-root" bind:this={printRoot}>{#if printing && shown && mode==='pdf'}{#each sheets as s,n}{@render sheet(s,n,true)}{/each}{/if}</div>
