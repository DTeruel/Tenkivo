<script lang="ts">
  import {tick} from 'svelte';
  import type {Destination,Item,Project} from './model';
  let {project,identity,objectLink,navigate}:{project:Project;identity:string;objectLink:(item:Item)=>Destination|undefined;navigate:(to:Destination)=>void}=$props();
  let dialog:HTMLDialogElement, viewport:HTMLDivElement;
  let showDisconnected=$state(false),zoom=$state(100);
  let x=$state(0),y=$state(0);
  let drag=$state<{id:number;x:number;y:number;mode:'pan'|'nodes'|'box'}|undefined>();
  let selected=$state(new Set<string>());
  let rectangle=$state<{x:number;y:number;width:number;height:number}>();
  let offsets=$state<Record<string,{x:number;y:number}>>({});
  let saved=$state('{}'),storageKey='',saveError=$state('');
  const dirty=$derived(serializeLayout()!==saved);
  function serializeLayout(){
    return JSON.stringify({offsets,folded:[...folded].sort()});
  }
  let confirmClose:HTMLDialogElement;
  let pendingDestination:Destination|undefined;
  let movedNode=false;
  const key=(to:Destination)=>JSON.stringify([to.pageId,to.itemId]);
  const graph=$derived.by(()=>{
    const objects=new Map(project.pages.flatMap(p=>p.items.map(item=>[key({pageId:p.id,itemId:item.id}),{item,page:p}] as const)));
    const pages=new Set(project.pages.map(p=>p.id));
    const edges=new Map<string,{from:Destination;to:Destination;kind:string}>();
    const connected=new Set<string>();
    function add(from:Destination,to:Destination,kind:string){
      if(to.url || !pages.has(to.pageId) || (to.itemId && !objects.has(key(to))))return;
      edges.set(JSON.stringify([key(from),key(to),kind]),{from,to,kind});
      if(from.itemId)connected.add(key(from));
      if(to.itemId)connected.add(key(to));
    }
    for(const p of project.pages){
      for(const item of p.items){
        const from={pageId:p.id,itemId:item.id};
        for(const to of [objectLink(item),...(item.textLinks??[]).map(link=>link.to)])if(to)add(from,to,'reference');
      }
      for(const wire of p.connections??[])add({pageId:p.id,itemId:wire.from.objectId},{pageId:p.id,itemId:wire.to.objectId},'wire');
    }
    const branches=project.pages.map(p=>({p,items:p.items.filter(item=>connected.has(key({pageId:p.id,itemId:item.id})))}));
    const angleStep=2*Math.PI/Math.max(1,branches.length);
    const radius=Math.max(225,branches.length*210/(2*Math.PI));
    const extent=radius+120+Math.max(0,...branches.map(b=>Math.ceil(b.items.length/3)))*145;
    const nodes=new Map<string,{x:number;y:number;name:string;to:Destination;page:boolean}>();
    function node(to:Destination,name:string,angle:number,distance:number){
      nodes.set(key(to),{to,name,x:extent+Math.cos(angle)*distance,y:extent+Math.sin(angle)*distance,page:!to.itemId});
    }
    branches.forEach(({p,items},i)=>{
      const angle=i*angleStep-Math.PI/2;
      node({pageId:p.id},p.name,angle,radius);
      const spread=Math.min(angleStep/3,.55);
      const firstRow=Math.max(radius+145,210/spread);
      items.forEach((item,j)=>{
        const offset=j%3===0?0:j%3===1?-spread:spread;
        node({pageId:p.id,itemId:item.id},item.name,angle+offset,firstRow+Math.floor(j/3)*145);
      });
    });
    const outside=[...nodes.values()].reduce((max,n)=>Math.max(max,Math.abs(n.x-extent),Math.abs(n.y-extent)),0);
    const size=2*Math.ceil(Math.max(extent,outside+120));
    return {nodes,edges:[...edges.values()],extent,size,disconnected:[...objects].filter(([id])=>!connected.has(id)).map(([,value])=>value)};
  });
  const margin=$derived(graph.size/2-graph.extent);
  let folded=$state(new Set<string>());
  const parents=$derived.by(()=>{
    const result=new Map<string,string>();
    for(const page of project.pages){
      const pageKey=key({pageId:page.id});
      if(page.parentId)result.set(pageKey,key({pageId:page.parentId}));
      for(const item of page.items){
        const id=key({pageId:page.id,itemId:item.id});
        if(!graph.nodes.has(id))continue;
        const parent=item.parent?key({pageId:page.id,itemId:item.parent}):pageKey;
        result.set(id,graph.nodes.has(parent)?parent:pageKey);
      }
    }
    return result;
  });
  const expandable=$derived(new Set(parents.values()));
  function visibleAncestor(id:string){
    let visible=id;
    const seen=new Set([id]);
    for(let parent=parents.get(id);parent && !seen.has(parent);parent=parents.get(parent)){
      seen.add(parent);
      if(folded.has(parent))visible=parent;
    }
    return visible;
  }
  function toggleBranch(id:string){
    const next=new Set(folded);
    if(!next.delete(id))next.add(id);
    folded=next;
    selected=new Set([...selected].filter(node=>visibleAncestor(node)===node));
  }
  const positioned=$derived(new Map([...graph.nodes].map(([id,node])=>{
    const offset=offsets[id];
    return [id,offset?{...node,x:node.x+offset.x,y:node.y+offset.y}:node] as const;
  })));
  const visibleNodes=$derived([...positioned].filter(([id])=>visibleAncestor(id)===id));
  const visibleEdges=$derived.by(()=>{
    const result=new Map<string,{from:string;to:string;kind:string}>();
    for(const edge of graph.edges){
      const source=key(edge.from),target=key(edge.to);
      const from=visibleAncestor(source),to=visibleAncestor(target);
      const redirected=from!==source || to!==target;
      if(redirected && from===to)continue;
      const kind=redirected?'redirected':edge.kind;
      result.set(JSON.stringify([from,to,kind]),{from,to,kind});
    }
    return [...result.values()];
  });
  async function center(){
    await tick();
    x=(viewport.clientWidth-graph.size*zoom/100)/2;
    y=(viewport.clientHeight-graph.size*zoom/100)/2;
  }
  function setZoom(value:number,anchorX=viewport.clientWidth/2,anchorY=viewport.clientHeight/2){
    const next=Math.max(5,Math.min(150,value));
    const ratio=next/zoom;
    x=anchorX-(anchorX-x)*ratio;
    y=anchorY-(anchorY-y)*ratio;
    zoom=next;
  }
  function wheel(event:WheelEvent){
    event.preventDefault();
    const bounds=viewport.getBoundingClientRect();
    const delta=Math.max(-200,Math.min(200,event.deltaY));
    setZoom(zoom*Math.exp(-delta*.002),event.clientX-bounds.left-viewport.clientLeft,event.clientY-bounds.top-viewport.clientTop);
  }
  function startPan(event:PointerEvent){
    if(drag || (event.button!==0 && event.button!==1))return;
    const button=event.target instanceof Element?event.target.closest<HTMLElement>('[data-map-node]'):null;
    const node=event.button===0?button?.dataset.mapNode:undefined;
    const mode=event.button===1?'pan':node?'nodes':'box';
    event.preventDefault();
    if(node)button!.focus({preventScroll:true});
    if(mode==='box')selected=new Set();
    else if(node && !selected.has(node))selected=new Set([node]);
    (node?button!:viewport).setPointerCapture(event.pointerId);
    movedNode=false;
    drag={id:event.pointerId,x:event.clientX,y:event.clientY,mode};
  }
  function pan(event:PointerEvent){
    if(drag?.id!==event.pointerId)return;
    const dx=event.clientX-drag.x,dy=event.clientY-drag.y;
    if(drag.mode==='box'){
      const bounds=viewport.getBoundingClientRect();
      const left=Math.min(drag.x,event.clientX)-bounds.left-viewport.clientLeft;
      const top=Math.min(drag.y,event.clientY)-bounds.top-viewport.clientTop;
      const width=Math.abs(dx),height=Math.abs(dy);
      rectangle={x:left,y:top,width,height};
      const scale=zoom/100;
      selected=new Set(visibleNodes.filter(([,n])=>{
        const nx=x+(n.x+margin)*scale,ny=y+(n.y+margin)*scale;
        return nx>=left && nx<=left+width && ny>=top && ny<=top+height;
      }).map(([id])=>id));
      return;
    }
    if(drag.mode==='nodes'){
      if(!movedNode && Math.hypot(dx,dy)<3)return;
      movedNode=true;
      for(const id of selected){
        const offset=offsets[id]??{x:0,y:0};
        offsets[id]={x:offset.x+dx*100/zoom,y:offset.y+dy*100/zoom};
      }
    }else{x+=dx;y+=dy;}
    drag={...drag,x:event.clientX,y:event.clientY};
  }
  function stopPan(event:PointerEvent){
    if(drag?.id!==event.pointerId)return;
    drag=undefined;
    rectangle=undefined;
  }
  export function show(){
    folded=new Set();
    showDisconnected=false;
    storageKey='tenkivo-project-map:'+identity;
    offsets={};
    saveError='';
    try{
      const layout=JSON.parse(localStorage.getItem(storageKey)??'{}')??{};
      const entries=Object.entries(layout.offsets??layout);
      offsets=Object.fromEntries(entries.filter((entry):entry is [string,{x:number;y:number}]=>{
        const [id,value]=entry;
        const point=value as {x?:number;y?:number}|null;
        return graph.nodes.has(id) && Number.isFinite(point?.x) && Number.isFinite(point?.y);
      }));
      if(Array.isArray(layout.folded))folded=new Set(layout.folded.filter((id:unknown)=>typeof id==='string' && expandable.has(id)));
    }catch{saveError='Could not load the saved layout.';}
    saved=serializeLayout();
    selected=new Set();
    zoom=Math.max(10,Math.min(100,Math.floor(65000/graph.size)));
    dialog.showModal();
    void center();
  }
  function saveLayout(){
    try{
      const layout=serializeLayout();
      localStorage.setItem(storageKey,layout);
      saved=layout;
      saveError='';
      return true;
    }catch{
      saveError='Could not save the map layout.';
      return false;
    }
  }
  function finishClose(to?:Destination){
    if(confirmClose.open)confirmClose.close();
    dialog.close();
    if(to)navigate(to);
  }
  function requestClose(to?:Destination){
    if(!dirty){finishClose(to);return;}
    pendingDestination=to;
    confirmClose.showModal();
  }
  function visit(to:Destination){requestClose(to);}
</script>

<dialog bind:this={dialog} aria-label="Project map" oncancel={event=>{event.preventDefault();requestClose();}}>
  <div class="toolbar">
    <h2>Project map</h2>
    <label>Zoom <input type="range" min="5" max="150" step="any" value={zoom} oninput={event=>setZoom(event.currentTarget.valueAsNumber)}/><output>{Math.round(zoom)}%</output></label>
    <button onclick={center}>Center</button>
    <button disabled={!dirty} onclick={saveLayout}>{dirty?'Save layout *':'Save layout'}</button>
    <button aria-label="Close project map" onclick={()=>requestClose()}>×</button>
  </div>
  {#if saveError}<p role="alert">{saveError}</p>{/if}
  <div class="layout">
    <div class="map-viewport" role="region" aria-label="Project map canvas" class:panning={drag?.mode==='pan'} bind:this={viewport} onwheel={wheel}
      onpointerdown={startPan} onpointermove={pan} onlostpointercapture={stopPan}>

      <svg width={graph.size*zoom/100} height={graph.size*zoom/100}
        style:transform={'translate('+x+'px,'+y+'px)'}
        viewBox={[-margin,-margin,graph.size,graph.size].join(' ')} aria-label="Project connections">
        <defs><marker id="project-map-arrow" viewBox="0 0 10 10" refX="10" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0 0L10 5L0 10Z" fill="context-stroke"/></marker></defs>
        {#each visibleNodes as [id,n] (id)}
          {@const parent=positioned.get(parents.get(id)??'')}
          <line class="branch" x1={parent?.x??graph.extent} y1={parent?.y??graph.extent} x2={n.x} y2={n.y}/>
        {/each}
        {#each visibleEdges as edge}
          {@const a=positioned.get(edge.from)}
          {@const b=positioned.get(edge.to)}
          {#if a && b}
            {@const dx=b.x-a.x}
            {@const dy=b.y-a.y}
            {@const t=Math.min(.48,1/Math.max(Math.abs(dx)/81,Math.abs(dy)/20,1))}
            {#if a===b}
              <path class={edge.kind} d={`M${a.x-50},${a.y-19} c-45,-62 145,-62 100,0`} marker-end="url(#project-map-arrow)"/>
            {:else}
              <line class={edge.kind} x1={a.x+dx*t} y1={a.y+dy*t} x2={b.x-dx*t} y2={b.y-dy*t} marker-end="url(#project-map-arrow)"/>
            {/if}
          {/if}
        {/each}
        <foreignObject x={graph.extent-110} y={graph.extent-24} width="220" height="48">
          <div class="node root" title={project.name}>{project.name}</div>
        </foreignObject>
        {#each visibleNodes as [id,n] (id)}
          <foreignObject x={n.x-80} y={n.y-19} width="160" height="38">
            <button class="node" class:page={n.page} class:map-selected={selected.has(key(n.to))} data-map-node={key(n.to)} title={n.name}
              onclick={event=>{if(event.detail===0)visit(n.to);}}
              ondblclick={()=>{if(!movedNode)visit(n.to);}}>{n.name}</button>
          </foreignObject>
          {#if expandable.has(id)}
            <foreignObject x={n.x+81} y={n.y-12} width="24" height="24">
              <button class="branch-toggle" aria-expanded={!folded.has(id)}
                aria-label={(folded.has(id)?'Expand ':'Collapse ')+n.name}
                onpointerdown={event=>{if(event.button===0)event.stopPropagation();}}
                onclick={()=>toggleBranch(id)}>{folded.has(id)?'+':'−'}</button>
            </foreignObject>
          {/if}
        {/each}
      </svg>
      {#if rectangle}<div class="map-selection" style:left={rectangle.x+'px'} style:top={rectangle.y+'px'} style:width={rectangle.width+'px'} style:height={rectangle.height+'px'}></div>{/if}
    </div>
    <aside class="disconnected" class:folded={!showDisconnected} aria-label="Disconnected objects">
      <button class="disconnected-toggle" aria-expanded={showDisconnected} aria-controls="map-disconnected-list"
        onclick={()=>showDisconnected=!showDisconnected}>
        <span aria-hidden="true">{showDisconnected?'›':'‹'}</span>
        <span>Disconnected objects ({graph.disconnected.length})</span>
      </button>
      <div id="map-disconnected-list" hidden={!showDisconnected}>
        {#each graph.disconnected as {item,page}}
          <button onclick={()=>visit({pageId:page.id,itemId:item.id})}>{item.name}<small>{page.name}</small></button>
        {:else}<p>All objects are connected.</p>{/each}
      </div>
    </aside>
  </div>
  <p class="legend"><span>— Canvas connections</span><span>┄ Internal links</span><strong>┄ Links to folded branches</strong></p>
</dialog>
<dialog class="map-close" bind:this={confirmClose} aria-label="Unsaved map changes">
  <h2>Save map layout?</h2>
  <p>The map layout has unsaved changes.</p>
  {#if saveError}<p role="alert">{saveError}</p>{/if}
  <div class="dialog-actions">
    <button onclick={()=>confirmClose.close()}>Cancel</button>
    <button onclick={()=>finishClose(pendingDestination)}>Discard</button>
    <button onclick={()=>{if(saveLayout())finishClose(pendingDestination);}}>Save</button>
  </div>
</dialog>

<style>
  dialog{width:96vw;max-width:96vw;max-height:92vh;padding:14px}
  .map-close{width:min(360px,92vw)}
  .toolbar,.legend{display:flex;align-items:center;gap:12px;flex-wrap:wrap}
  h2{margin:0 auto 0 0}.toolbar label{display:flex;align-items:center;gap:6px;margin:0}.toolbar input{width:auto}
  .layout{display:flex;height:72vh;margin-top:12px;gap:10px}
  .map-viewport{position:relative;flex:1;min-width:0;overflow:clip;background:var(--field);border:1px solid var(--line);border-radius:8px}
  .map-viewport.panning,.map-viewport.panning button{cursor:grabbing;user-select:none}
  svg{position:absolute;inset:0 auto auto 0;display:block;overflow:visible}
  .node[data-map-node]{cursor:default;user-select:none;touch-action:none}
  .map-viewport.panning .node[data-map-node]{cursor:grabbing}
  .node.map-selected{box-shadow:inset 0 0 0 2px var(--accent);background:var(--wash)}
  .branch-toggle{width:24px;height:24px;padding:0}
  .redirected{fill:none;stroke:#e8a94e;stroke-width:2;stroke-dasharray:4 4}
  .legend strong{color:#e8a94e;font-weight:500}
  .map-selection{position:absolute;pointer-events:none;border:1px solid var(--accent);background:color-mix(in srgb,var(--accent) 15%,transparent)}
  .disconnected{width:min(250px,33%);flex:none;display:flex;flex-direction:column;min-height:0;border-left:1px solid var(--line)}
  .disconnected.folded{width:32px}
  .disconnected-toggle{display:flex;align-items:center;gap:8px;width:100%;text-align:left}
  .folded .disconnected-toggle{flex-direction:column;padding:8px 3px}
  .folded .disconnected-toggle span:last-child{writing-mode:vertical-rl;white-space:nowrap}
  #map-disconnected-list{overflow:auto;padding:6px}
  #map-disconnected-list button{display:grid;text-align:left;width:100%;margin-bottom:5px;overflow-wrap:anywhere}
  .node{display:block;width:100%;height:100%;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;border:1px solid var(--line);border-radius:7px;background:var(--panel);color:var(--ink);padding:8px 10px;text-align:center}
  .page,.root{border-color:var(--accent);font-weight:650}.root{display:grid;align-content:center;font-size:17px}
  .branch,.reference,.wire{fill:none;stroke-width:1.75}.branch{stroke:var(--line)}.reference{stroke:#ad86eb;stroke-dasharray:6 4}.wire{stroke:#54b9c9}
  .legend{margin:8px 0 0;font-size:12px}.legend span:first-child{color:#54b9c9}.legend span:last-child{color:#ad86eb}
</style>
