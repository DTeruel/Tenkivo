<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import {connectionPath,portPosition,portSides} from './connections';
  import {collectSelection,preparePaste,remapLinks,type CanvasClipboard} from './canvasClipboard';
  import {shareSnapshot} from './projectSnapshot';
  import {prepareClipboardImage} from './clipboardImage';
  import {packDraft,draftsFor,readDraft,removeDrafts,type Changes,type Geometry,type DraftHeader} from './recovery';
  import {duplicatePages} from './pageClipboard';
  import DrawingStroke from './DrawingStroke.svelte';
  import ColorDiagram from './ColorDiagram.svelte';
  import TableEditor from './TableEditor.svelte';
  import AiImages from './AiImages.svelte';
  import VersionChanges from './VersionChanges.svelte';
  import ProjectMap from './ProjectMap.svelte';
  let projectMap=$state<ProjectMap>(null!);
  import AiChat from './AiChat.svelte';
  import DockPanel from './DockPanel.svelte';
  import type { DockId } from './DockPanel.svelte';
  import {canvasEdges,canvasDropTarget,type CanvasEdge} from './canvasDock';
  import ExportDialog from './ExportDialog.svelte';
  import AttachmentImage from './AttachmentImage.svelte';
  import CanvasImage from './CanvasImage.svelte';
  import type {ImageCrop} from './model';
  import MediaPlayer from './MediaPlayer.svelte';
  import {materializeAttachment} from './sharedAttachment';
  import {getCurrentWebview} from '@tauri-apps/api/webview';
  import {getCurrentWindow} from '@tauri-apps/api/window';
  import {getVersion} from '@tauri-apps/api/app';
  import {mediaKind,videoId,webAddress,type Attachment} from './model';
  import {invoke,diagnostics,recordActivity,recordError,collectNativeDiagnostics} from './diagnostics.svelte';
  import GitHubProjectUsers from './GitHubProjectUsers.svelte';
  import KeyboardShortcuts from './KeyboardShortcuts.svelte';
  import {PagePresence,type PageEditor} from './pagePresence.svelte';
  function showLogs(){
    if(!dialog.open)ask('Editor logs');
    if(dialogType==='Editor logs')diagnostics.unreadErrors=0;
  }
  import { invoke as rawInvoke, isTauri } from '@tauri-apps/api/core';
  import { open, save, confirm } from './diagnostics.svelte';
  import { frameHeaderText, defaultCatalog, tagPresets, availablePresetTags, addTagPreset, editBody, item, page, snapDefaults, textParts, treeRows, validProject, migrateLegacyDiagrams } from './model';
  import {richNote} from './richNote';
  import {renderMarkdown,looksLikeMarkdown} from './markdown';
  import {toggleStyle,type NoteStyle} from './model';
  let backgroundPreview=$state.raw<{items:Item[];color:string}>();
  const framePalette=[
    '#4ea0ff','#ff785a','#51c78b','#b785ee','#edc450','#32bdc8',
    '#e66fa8','#9bb24e','#6876dc','#d58d42','#8c664e','#a1aebb',
  ];
  const noteStyles:NoteStyle[]=['bold','italic','underline'];
  function formatNote(style:NoteStyle){
    if(!editing || !active || range?.id!==active.id || range.start===range.end)return;
    if(active.markdown){
      const marker=style==='bold'?'**':style==='italic'?'*':'<u>';
      const end=style==='underline'?'</u>':marker;
      active.body=active.body.slice(0,range.start)+marker+active.body.slice(range.start,range.end)+end+active.body.slice(range.end);
    }else toggleStyle(active,range.start,range.end,style);
    change();
  }
  import ContextFlyout from './ContextFlyout.svelte';
  import { bounds, contains, resize, mapChild, enclosure, snap } from './geometry';
  import type {CommentThread} from './model';
  import type { Box } from './geometry';
  import type { Department, Destination, Item, Kind, Page, TextLink, ProjectUser, PageVersion, BrushStroke, ObjectPort, Project } from './model';

  const tenkivoIcon=new URL('../src-tauri/icons/icon.png',import.meta.url).href;
  import {renderImagePlaceholder} from './image-placeholder';
  let appVersion=$state('Loading…');

  function fitText(node:HTMLElement, options:{enabled?:boolean;size:number;text:string}){
    let frame=0;
    function measure(){
      cancelAnimationFrame(frame);frame=requestAnimationFrame(()=>{
        if(!options.enabled){node.style.fontSize=options.size+'px';return;}
        let low=1,high=options.size;
        while(low<high){const middle=Math.ceil((low+high)/2);node.style.fontSize=middle+'px';
          if(node.scrollHeight<=node.clientHeight+1 && node.scrollWidth<=node.clientWidth+1)low=middle;else high=middle-1;}
        node.style.fontSize=low+'px';
      });
    }
    const observer=new ResizeObserver(measure);observer.observe(node);measure();
    return {update(next:typeof options){options=next;measure();},destroy(){observer.disconnect();cancelAnimationFrame(frame);}};
  }
  const initial:Project={version:1,name:'',pages:[page('Overview')]};
  let welcome=$state(true),launching=$state(false),welcomeError=$state(''),creationError=$state('');
  const androidViewer=isTauri() && /Android/i.test(navigator.userAgent);
  const appName=androidViewer?'Tenkivo Reader':'Tenkivo';
  let mobilePages=$state<HTMLDialogElement>(null!);
  let startup=$state(localStorage.getItem('studio-startup')??'welcome');
  type ProjectOpeningMode='read'|'edit';
  let projectOpeningMode=$state<ProjectOpeningMode>(localStorage.getItem('studio-project-opening-mode')==='edit'?'edit':'read');
  let openingModeDialog:HTMLDialogElement;
  let draftOpeningMode=$state<ProjectOpeningMode>('read');
  let openingModePromptShown=false;
  let openNextProjectInReadMode=false;
  function setProjectOpeningMode(mode:ProjectOpeningMode){
    projectOpeningMode=mode;
    localStorage.setItem('studio-project-opening-mode',mode);
  }
  function resetOpeningModePrompt(){
    openingModePromptShown=false;
    localStorage.removeItem('studio-hide-opening-mode-prompt');
    recordActivity('Settings','The opening mode prompt will appear on the next manual switch to edit mode.');
  }
  function requestEditing(){
    if(androidViewer || download)return;
    const canChooseOpeningMode=!onlineProject || (onlineIdentity && onlineProject.writable);
    if(canChooseOpeningMode && !openingModePromptShown && localStorage.getItem('studio-hide-opening-mode-prompt')!=='true'){
      openingModePromptShown=true;
      draftOpeningMode=projectOpeningMode;
      openingModeDialog.showModal();
      return;
    }
    selectEditor();
  }
  function finishOpeningModePrompt(apply:boolean){
    if(apply){
      setProjectOpeningMode(draftOpeningMode);
      localStorage.setItem('studio-hide-opening-mode-prompt','true');
    }
    openingModeDialog.close();
    selectEditor();
  }
  let openingEditPending=false;
  type Recent={name:string;path:string};
  function readRecent():Recent[]{
    try{const list:unknown=JSON.parse(localStorage.getItem('studio-recent')??'[]');
      return Array.isArray(list)?list.filter(v=>v && typeof v.name==='string' && typeof v.path==='string'):[];}
    catch{return [];}
  }
  let recent=$state<Recent[]>(readRecent()),availability=$state<Record<string,string>>({});
  const lastOnlineProjectKey='studio-last-online-project';
  function readLastOnlineProject():Pick<OnlineProject,'repo'|'branch'>|undefined{
    try{
      const value=JSON.parse(localStorage.getItem(lastOnlineProjectKey)??'null');
      if(typeof value?.repo==='string' && typeof value.branch==='string')return value;
    }catch{/* An invalid saved location cannot be reopened. */}
  }
  function rememberOnlineProject(remote:OnlineProject){
    localStorage.setItem(lastOnlineProjectKey,JSON.stringify({repo:remote.repo,branch:remote.branch}));
    localStorage.removeItem('studio-last');
  }
  function rememberProject(location:string){
    if(!location)return;
    recent=[{name:project.name,path:location},...recent.filter(v=>v.path!==location)];
    localStorage.setItem('studio-recent',JSON.stringify(recent));
    localStorage.setItem('studio-last',location);
    localStorage.removeItem(lastOnlineProjectKey);
  }
  function forgetProject(location:string){
    recent=recent.filter(v=>v.path!==location);
    localStorage.setItem('studio-recent',JSON.stringify(recent));
    if(localStorage.getItem('studio-last')===location)localStorage.removeItem('studio-last');
  }
  async function openRecentFolder(location:string){
    welcomeError='';
    try{await invoke('open_project_folder',{path:location});}
    catch(error){welcomeError='Could not open the project folder · '+String(error);}
  }
  async function checkRecent(){
    if(!isTauri())return;
    await Promise.all(recent.map(async v=>{
      try{availability[v.path]=await invoke<string>('project_availability',{path:v.path});}
      catch{availability[v.path]='Unavailable';}
    }));
  }
  async function openRecent(location:string){
    if(launching || busy)return;
    launching=true;welcomeError='';
    try{if(await confirmUnsaved('open'))await openProjectWithProgress(()=>invoke<string>('open_project',{path:location}),location);}
    catch(error){welcomeError='Could not open '+location+' · '+String(error);await checkRecent();}
    finally{launching=false;}
  }
  let project = $state(initial), current = $state(initial.pages[0].id);
  let board = $derived(project.pages.find(p=>p.id===current)!);
  const pageImages=$derived(new Map(project.pages.map(page=>[page.id,page.coverImage])));
  let ids=$state<string[]>([]);
  let canvasClipboard=$state.raw<CanvasClipboard>();
  let pageClipboard=$state.raw<{pages:Page[];token:string}>();
  let selectedPages=$state<string[]>([]),pageAnchor='';
  let clipboardSource:{generation:number;path:string;repo?:string;departments:typeof defaultCatalog};
  let projectGeneration=0;
  function rememberClipboardSource(){
    clipboardSource={generation:projectGeneration,path,repo:onlineProject?.repo,
      departments:catalog.map(tag=>({...tag}))};
  }
  function selectTreePage(e:MouseEvent,p:Page){
    if(suppressPageClick){suppressPageClick=false;return;}
    focusArea='tree';
    if(e.shiftKey){
      const rows=visiblePageRows.map(row=>row.p.id);
      const start=rows.indexOf(pageAnchor),end=rows.indexOf(p.id);
      if(start<0){pageAnchor=p.id;selectedPages=[p.id];return;}
      const range=rows.slice(Math.min(start,end),Math.max(start,end)+1);
      selectedPages=e.ctrlKey || e.metaKey?[...new Set([...selectedPages,...range])]:range;
    }else if(e.ctrlKey || e.metaKey){
      pageAnchor=p.id;
      selectedPages=selectedPages.includes(p.id)?selectedPages.filter(id=>id!==p.id):[...selectedPages,p.id];
    }else void navigate(p);
  }
  function copyPage(p:Page,event?:ClipboardEvent){
    if(download)return;
    const selection=new Set(selectedPages.includes(p.id)?selectedPages:[p.id]);
    const pages=treeRows(project.pages).filter(({p})=>selection.has(p.id)).map(({p})=>{
      const copy=$state.snapshot(p);
      if(!p.parentId || !selection.has(p.parentId))copy.departments=[...pageTags.get(p.id)??[]];
      for(const item of copy.items){
        if(!item.attachment && item.markdown)item.attachment=localTextSource(item);
      }
      return copy;
    });
    const token='Tenkivo pages '+crypto.randomUUID();
    pageClipboard={pages,token};canvasClipboard=undefined;rememberClipboardSource();
    if(event){event.clipboardData?.setData('text/plain',token);event.preventDefault();}
    else void navigator.clipboard?.writeText(token).catch(()=>{});
    menu=undefined;status=pages.length===1?'Copied page: '+p.name:'Copied '+pages.length+' pages';
  }
  async function transferClipboardItems(items:Item[],source:typeof clipboardSource,pageBatch=false){
    const same=source.generation===projectGeneration;
    const transferred=new Map<string,Attachment>();
    for(const item of items){
      const attachment=item.attachment;
      if(!attachment)continue;
      const copyExternal=pageBatch && !attachment.local && (!same || item.markdown);
      if(same && !copyExternal)continue;
      if(!onlineProject && !attachment.local && !copyExternal)continue;
      const key=JSON.stringify(attachment);
      const cached=transferred.get(key);
      if(cached){item.attachment={...cached};continue;}
      if(!onlineProject && !path)throw Error('Save the destination project before copying files.');

      if(onlineProject && attachment.shared?.blob && source.repo?.toLowerCase()===onlineProject.repo.toLowerCase())continue;
      const file=attachment.shared
        ? await invoke<string>('online_attachment_path',{repo:source.repo,attachment})
        : await invoke<string>('clipboard_attachment_path',{project:source.path,attachment});
      if(onlineProject){
        if(attachment.folder)throw Error('GitHub attachments must be files. Archive the folder before copying '+item.name+'.');
        const repo=onlineProject.repo;
        const size=await invoke<number>('online_attachment_size',{path:file});
        if(size>5*1024*1024 && !await confirm('This attachment is larger than 5 MiB. Copy it to the online project?'))throw Error('Paste canceled.');
        item.attachment=await invoke<Attachment>('stage_online_attachment',{repo,path:file});
      }else{
        const [imported]=await invoke<{attachment:Attachment}[]>('import_attachments',{project:path,paths:[file],local:!!path});
        item.attachment=imported.attachment;
      }
      transferred.set(key,item.attachment);
    }
  }
  function clipboardTags(tags:string[],source:typeof clipboardSource){
    return tags.flatMap(id=>{
      const name=source.departments.find(d=>d.id===id)?.name;
      const match=catalog.find(d=>name && d.name.toLowerCase()===name.toLowerCase());
      return match?[match.id]:[];
    });
  }
  function adaptClipboardItems(items:Item[],source:typeof clipboardSource,destination:Page){
    if(source.generation===projectGeneration)return;
    const pages=[...project.pages,destination];
    const valid=(to:{pageId:string;itemId?:string})=>pages.some(p=>p.id===to.pageId && (!to.itemId || p.items.some(item=>item.id===to.itemId)));
    for(const item of items){
      item.departments=clipboardTags(item.departments??[item.department],source);
      if(item.link && !valid(item.link))delete item.link;
      item.textLinks=item.textLinks?.filter(link=>valid(link.to));
      if(item.target && !valid({pageId:item.target}))delete item.target;
    }
  }
  async function pastePage(parent?:Page){
    if(!editing || busy || download || !pageClipboard)return;
    const owner=project,source=clipboardSource;
    busy=true;menu=undefined;
    try{
      const {copies,addedTags,missing}=duplicatePages(pageClipboard.pages,parent?.id,project.pages,source.departments,catalog);
      if(missing.size && !await confirm(missing.size+' link target(s) are outside the copied pages and missing from this project. Paste without those links?'))return;
      await transferClipboardItems(copies.flatMap(p=>p.items),source,true);
      if(project!==owner || !editing || (parent && !project.pages.includes(parent)))return;
      commit();
      if(addedTags.length)project.catalog=[...catalog,...addedTags];
      project.pages.push(...copies);
      if(parent){
        const expanded=new Set(collapsedBranches);
        let ancestor:Page|undefined=parent;
        while(ancestor){expanded.delete(ancestor.id);ancestor=project.pages.find(p=>p.id===ancestor?.parentId);}
        collapsedBranches=expanded;
      }
      change();await navigate(copies[0]);selectedPages=copies.map(p=>p.id);
      status=copies.length===1?'Pasted page: '+copies[0].name:'Pasted '+copies.length+' pages';
    }catch(error){status='Could not paste pages: '+String(error);recordError('Paste pages',error);}
    finally{busy=false;}
  }
  let picked=$derived(board.items.filter(o=>ids.includes(o.id)));
  let active=$derived(picked.length===1?picked[0]:undefined);
  const imageSelection=$derived(picked.length>1 && picked.every(item=>item.kind==='Image')?picked:[]);
  function commonValue<T>(items:Item[],read:(item:Item)=>T){
    const first=read(items[0]);
    return items.every(item=>Object.is(read(item),first))?{value:first,mixed:false}:{value:undefined,mixed:true};
  }
  function updateSelection(items:Item[],update:(item:Item)=>void){
    if(!editing || items.some(item=>!board.items.includes(item)))return;
    commit();typingField=null;
    for(const item of items)update(item);
    change();
  }
  function updateImageDimensions(field:'w'|'h'|'rotation',input:HTMLInputElement,value?:number){
    if(!input.value.trim() || !Number.isFinite(input.valueAsNumber)){
      input.value=value===undefined?'':String(value);
      return;
    }
    const next=field==='rotation'?input.valueAsNumber:Math.max(1,input.valueAsNumber);
    if(next===value){input.value=String(next);return;}
    input.value=String(next);
    updateSelection(imageSelection,item=>{item[field]=next;});
  }
  let liveBox=$state<Box>();
  let box=$derived(liveBox ?? (picked.length?enclosure(picked):undefined));
  let affected=$derived(board.items.filter(o=>ids.includes(o.id) || (o.parent && ids.includes(o.parent))));
  let marquee=$state<{x:number;y:number;endX:number;endY:number;prior:string[]}>();
  let settings:HTMLDialogElement;
  function readSnapDefaults():typeof snapDefaults{
    try{
      const values=JSON.parse(localStorage.getItem('studio-canvas-snap')??'null');
      if(values && [values.move,values.resize,values.rotate].every(n=>Number.isFinite(n) && n>=0))return values;
    }catch{/* Use the built-in defaults if local preferences are invalid. */}
    return {...snapDefaults};
  }
  let preferredSnap=$state(readSnapDefaults());
  let snapping=$derived((welcome?undefined:project.snap)??preferredSnap);
  function setSnap(key:keyof typeof snapDefaults,field:HTMLInputElement){
    if(!field.validity.valid || !Number.isFinite(field.valueAsNumber)){field.value=String(snapping[key]);return;}
    const next={...snapping,[key]:field.valueAsNumber};
    if(welcome){preferredSnap=next;localStorage.setItem('studio-canvas-snap',JSON.stringify(next));}
    else if(editing){project.snap=next;change();}
  }
  const snapKeys=['move','resize','rotate'] as const;
  let pagesSide=$state(localStorage.getItem('pages-side')??'left'), inspectorSide=$state(localStorage.getItem('inspector-side')??'right');
  const defaultDockOrder:DockId[]=['sidebar','search-panel','inspector','ai-chat','ai-images'];
  const savedDockOrder=localStorage.getItem('dock-order')?.split(',')??[];
  let dockOrder=$state.raw<DockId[]>([
    ...new Set([...savedDockOrder,...defaultDockOrder].filter((id):id is DockId=>defaultDockOrder.includes(id as DockId)))
  ]);
  $effect(()=>localStorage.setItem('dock-order',dockOrder.join(',')));
  const collapsedDocks=$derived.by(()=>{
    const docks={
      sidebar:{side:pagesSide,open:pagesOpen},
      inspector:{side:inspectorSide,open:inspectorOpen},
      'search-panel':{side:searchSide,open:searchOpen},
      'ai-chat':{side:aiSide,open:aiOpen},
      'ai-images':{side:imagesSide,open:imagesOpen}
    };
    return {
      left:dockOrder.filter(id=>!docks[id].open && docks[id].side==='left'),
      right:dockOrder.filter(id=>!docks[id].open && docks[id].side==='right')
    };
  });
  function collapsedSlot(id:DockId,side:string){
    const rail=side==='left'?collapsedDocks.left:collapsedDocks.right;
    return {index:rail.indexOf(id),count:rail.length};
  }
  function reorderDock(dock:DockId,neighbor:DockId,outer:boolean){
    const next=dockOrder.filter(id=>id!==dock);
    next.splice(next.indexOf(neighbor)+(outer?0:1),0,dock);
    dockOrder=next;
  }
  let canvasToolbarSide=$state<CanvasEdge>(canvasEdges.find(edge=>edge===localStorage.getItem('canvas-toolbar-side'))??'bottom');
  let canvasArea=$state<HTMLDivElement>(null!);
  let dockDrag=$state<{id:number;x:number;y:number;moving:boolean;target?:CanvasEdge}>();
  $effect(()=>{
    localStorage.setItem('canvas-toolbar-side',canvasToolbarSide);
  });
  function beginCanvasDock(e:PointerEvent){
    e.stopPropagation();
    if(e.button!==0 || !e.isPrimary)return;
    menu=undefined;
    if(historyMenu)historyMenu.open=false;
    dockDrag={id:e.pointerId,x:e.clientX,y:e.clientY,moving:false};
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function moveCanvasDock(e:PointerEvent){
    if(!dockDrag || e.pointerId!==dockDrag.id)return;
    e.stopPropagation();
    if(!dockDrag.moving && Math.hypot(e.clientX-dockDrag.x,e.clientY-dockDrag.y)<5)return;
    dockDrag.moving=true;
    dockDrag.target=canvasDropTarget(canvasArea.getBoundingClientRect(),e.clientX,e.clientY);
  }
  function finishCanvasDock(e:PointerEvent){
    if(!dockDrag || e.pointerId!==dockDrag.id)return;
    moveCanvasDock(e);
    if(dockDrag.moving && dockDrag.target)canvasToolbarSide=dockDrag.target;
    dockDrag=undefined;
  }
  function cancelCanvasDock(){
    dockDrag=undefined;
  }
  function canvasDockKey(e:KeyboardEvent){
    if(e.key==='Escape' && dockDrag){cancelCanvasDock();e.stopPropagation();return;}
    if(e.altKey || e.ctrlKey || e.metaKey || e.shiftKey)return;
    const edge=canvasEdges.find(edge=>e.key==='Arrow'+({top:'Up',bottom:'Down',left:'Left',right:'Right'}[edge]));
    if(!edge)return;
    e.preventDefault();e.stopPropagation();
    canvasToolbarSide=edge;
  }
  let pagesOpen=$state(localStorage.getItem('pages-open')!=='false'), inspectorOpen=$state(localStorage.getItem('inspector-open')!=='false');
  $effect(()=>{localStorage.setItem('pages-side',pagesSide);localStorage.setItem('inspector-side',inspectorSide);localStorage.setItem('pages-open',String(pagesOpen));localStorage.setItem('inspector-open',String(inspectorOpen));});
  let menu=$state<{x:number;y:number;item?:Item;page?:Page;canvas?:boolean;point?:{x:number;y:number}}>(), pendingPage=$state<Page>();
  let focusArea:'tree'|'canvas'='canvas';
  let history=$state<{page:string;x:number;y:number;zoom:number;ids:string[]}[]>([]), cursor=$state(-1);
  let historyLimit=$state(normalizeLimit(Number(localStorage.getItem('navigation-limit')??10)));
  let historyMenu=$state<HTMLDetailsElement>(null!), fileMenu=$state<HTMLDetailsElement>(null!);
  let githubMenu=$state<HTMLDetailsElement>();
  let pageParent:string|undefined;
  let createAsFolder=$state(false);
  function normalizeLimit(n:number){return Number.isFinite(n)?Math.max(1,Math.min(100,Math.round(n))):10;}
  function trimHistory(){
    if(history.length<=historyLimit)return;
    const start=Math.min(history.length-historyLimit,Math.max(0,cursor-historyLimit+1));
    history=history.slice(start,start+historyLimit);cursor-=start;
  }
  function setLimit(n:number){historyLimit=normalizeLimit(n);localStorage.setItem('navigation-limit',String(historyLimit));trimHistory();}
  function view(){return {page:current,x:tx,y:ty,zoom,ids:[...ids]};}
  const draftImages=new Map<string,Blob>();
  function resetViews(){draftImages.clear();fullRecovery=true;pendingGeometry=[];clearTimeout(recoveryTimer);recoveryTimer=undefined;recoverySession=crypto.randomUUID();recoverable=[];folderCanvas='';searchQuery='';searchTag='';modifiedPage='';wire=undefined;selectedConnection='';history=[];cursor=-1;filters=[];collapsedBranches=new Set();ids=[];menu=undefined;projectGeneration++;}
  function projectViewKey(normalizePath=false){
    const localPath=normalizePath && /^[a-z]:[\\/]|^\\\\/i.test(path)
      ? path.replace(/\\/g,'/').toLowerCase()
      : path;
    const identity=onlineProject
      ? ['online',onlineProject.repo.toLowerCase(),onlineProject.branch]
      : path ? ['local',localPath] : ['document',project.pages[0]?.id];
    return 'tenkivo-project-view:'+JSON.stringify(identity);
  }
  function saveProjectView(){
    try{localStorage.setItem(projectViewKey(true),JSON.stringify({page:current,filters,collapsed:[...collapsedBranches]}));}
    catch(error){recordError('Save project view',error);}
  }
  function restoreProjectView(){
    try{
      const saved=JSON.parse(localStorage.getItem(projectViewKey(true))??localStorage.getItem(projectViewKey())??'null');
      if(!androidViewer && Array.isArray(saved?.filters))filters=departments.filter(tag=>saved.filters.includes(tag));
      if(!androidViewer && Array.isArray(saved?.collapsed)){
        collapsedBranches=new Set(project.pages.filter(page=>saved.collapsed.includes(page.id)).map(page=>page.id));
      }
      return project.pages.find(page=>page.id===saved?.page)??project.pages[0];
    }catch(error){recordError('Restore project view',error);return project.pages[0];}
  }
  function rememberView(){if(cursor>=0)history[cursor]=view();}
  function travel(step:number){
    if(historyMenu)historyMenu.open=false;
    const dest=history[cursor+step];if(!dest)return;
    stopDrawing();wire=undefined;selectedConnection='';rememberView();cursor+=step;folderCanvas=dest.ids.length?dest.page:'';current=dest.page;selectedPages=[current];pageAnchor=current;saveProjectView();tx=dest.x;ty=dest.y;zoom=dest.zoom;ids=dest.ids.filter(id=>board.items.some(o=>o.id===id && (matchesTags(itemTags(o),filters))));
    inline='';range=undefined;gesture=undefined;liveBox=undefined;drag=undefined;marquee=undefined;menu=undefined;
  }
  function setFilters(next:Department[]){filters=next;ids=picked.filter(o=>matchesTags(itemTags(o),next)).map(o=>o.id);saveProjectView();}
  function context(e:MouseEvent,p?:Page,o?:Item){e.preventDefault();e.stopPropagation();selectedConnection='';if(o && !ids.includes(o.id))ids=[o.id];menu={x:e.clientX,y:e.clientY,item:o,page:p};}
  function placeContextMenu(element:HTMLElement,anchor:{x:number;y:number}){
    const position=()=>{
      const {width,height}=element.getBoundingClientRect();
      element.style.left=Math.max(4,Math.min(anchor.x,innerWidth-width-4))+'px';
      element.style.top=Math.max(4,Math.min(anchor.y,innerHeight-height-4))+'px';
    };
    const observer=new ResizeObserver(position);
    observer.observe(element);
    window.addEventListener('resize',position);
    position();
    return {destroy(){observer.disconnect();window.removeEventListener('resize',position);}};
  }
  function removeObjects(selection=ids){
    if(!editing || !selection.length)return;
    const removed=new Set(selection);
    board.connections=board.connections?.filter(c=>!removed.has(c.from.objectId) && !removed.has(c.to.objectId));
    board.items=board.items.filter(o=>!removed.has(o.id));
    for(const o of board.items)if(o.parent && removed.has(o.parent))o.parent=undefined;
    ids=[];menu=undefined;change();
  }
  function canvasClipboardBlocked(target:EventTarget|null){
    return welcome || drawingMode || !!document.querySelector('dialog[open]') ||
      (target instanceof Element && !!target.closest('textarea,input,select,[contenteditable]:not([contenteditable=false]),audio,video'));
  }
  function copyObjects(cut:boolean,event?:ClipboardEvent){
    if(waitingCanvas || (download && focusArea!=='canvas'))return;
    if(event && (canvasClipboardBlocked(event.target) || window.getSelection()?.isCollapsed===false))return;
    if(event && !cut && focusArea==='tree' && event.target instanceof Element){
      const id=event.target.closest<HTMLElement>('[data-page]')?.dataset.page;
      const p=project.pages.find(p=>p.id===id);
      if(p){const selected=selectedPages.includes(p.id)?p:project.pages.find(page=>selectedPages.includes(page.id));if(selected)copyPage(selected,event);return;}
    }
    if(cut && !editing){if(ids.length)status=readHint;return;}
    const selection=collectSelection(board,ids,cut);
    if(!selection)return;
    canvasClipboard=$state.snapshot(selection);
    pageClipboard=undefined;rememberClipboardSource();
    if(event){
      event.clipboardData?.setData('text/plain',selection.token);
      event.preventDefault();
    }else{
      void navigator.clipboard?.writeText(selection.token).catch(()=>{});
    }
    if(cut){
      commit();typingField=null;
      removeObjects(selection.items.map(o=>o.id));
    }
    menu=undefined;
    status=(cut?'Cut ':'Copied ')+selection.items.length+(selection.items.length===1?' object':' objects');
  }
  async function pasteObjects(point?:{x:number;y:number}){
    if(folderIndex)return;
    const clipboard=canvasClipboard;
    if(!clipboard || busy)return;
    const sourceProject=clipboardSource;
    const sameProject=sourceProject.generation===projectGeneration;
    if(!editing){status=readHint;return;}
    const movedIds=new Set(clipboard.items.map(o=>o.id));
    const pages=[...project.pages,...project.trash??[]];
    const move=sameProject && clipboard.cut && !clipboard.pastes && !pages.some(p=>p.items.some(o=>movedIds.has(o.id)));
    const source=enclosure(clipboard.items);
    const center={x:(width/2-tx)/zoom,y:(height/2-ty)/zoom};
    const offset=(move?0:clipboard.pastes+1)*24/zoom;
    const samePage=sameProject && clipboard.pageId===current;
    const sourceVisible=source.x*zoom+tx<width && source.y*zoom+ty<height &&
      (source.x+source.w)*zoom+tx>0 && (source.y+source.h)*zoom+ty>0;
    const origin=point ?? (samePage && sourceVisible
      ? {x:source.x+offset,y:source.y+offset}
      : {x:center.x-source.w/2+offset,y:center.y-source.h/2+offset});
    const pasted=preparePaste(clipboard,board,move,origin.x-source.x,origin.y-source.y);

    const destinationId=current;
    if(!sameProject){
      busy=true;
      try{await transferClipboardItems(pasted.items,sourceProject);}
      catch(error){status='Could not paste objects: '+String(error);recordError('Paste objects',error);return;}
      finally{busy=false;}
      if(destinationId!==current || !editing)return;
      adaptClipboardItems(pasted.items,sourceProject,{...board,items:[...board.items,...pasted.items]});
    }
    commit();typingField=null;
    if(move && !samePage){
      for(const p of pages)for(const o of p.items)remapLinks(o,to=>
        to.pageId===clipboard.pageId && to.itemId && movedIds.has(to.itemId) ? {...to,pageId:current} : to);
    }
    board.items.push(...pasted.items);
    if(pasted.connections.length)board.connections=[...board.connections??[],...pasted.connections];
    canvasClipboard={...clipboard,pastes:clipboard.pastes+1};
    const roots=new Set(pasted.roots);
    ids=pasted.items.filter(o=>roots.has(o.id) && matchesTags(itemTags(o),filters)).map(o=>o.id);
    selectedConnection='';frameOnly='';focusArea='canvas';menu=undefined;
    change();
    const hidden=pasted.items.some(o=>!matchesTags(itemTags(o),filters));
    status='Pasted '+pasted.items.length+(pasted.items.length===1?' object':' objects')+
      (hidden?' · Tag filters hide some pasted content':'');
  }
  function requestDelete(p:Page){if(!editing)return;pendingPage=p;menu=undefined;ask('Delete page');}
  async function deletePage(){
    const p=pendingPage;if(!p || !editing)return;
    project.trash=[...(project.trash??[]),p];for(const child of project.pages)if(child.parentId===p.id)child.parentId=p.parentId;
    project.pages=project.pages.filter(v=>v.id!==p.id);if(!project.pages.length)project.pages.push(page('Overview'));
    const next=project.pages.find(v=>v.id===current)??project.pages[0];history=[];cursor=-1;await navigate(next);dialog.close();change();
  }
  function restorePage(p:Page){if(!editing)return;if(!project.pages.some(v=>v.id===p.parentId))p.parentId=undefined;project.pages.push(p);project.trash=project.trash?.filter(v=>v.id!==p.id);change();}
  function emptyTrash(){
    if(!editing || !project.trash?.length)return;
    commit();
    project.trash=[];
    change();
    dialog.close();
  }
  const selectedRoots=$derived(picked.filter(o=>!o.parent || !ids.includes(o.parent)));
  function shiftSelectionRoot(object:Item,axis:'x'|'y',distance:number){
    object[axis]+=distance;
    for(const child of board.items)if(child.parent===object.id)child[axis]+=distance;
  }
  function align(axis:'x'|'y',factor:number){
    if(!editing || !box)return;
    const roots=selectedRoots;
    const group=enclosure(roots),size=axis==='x'?'w':'h';
    for(const o of roots){
      const b=bounds(o);
      shiftSelectionRoot(o,axis,group[axis]+group[size]*factor-b[axis]-b[size]*factor);
    }
    change();menu=undefined;
  }
  function distribute(axis:'x'|'y'){
    if(!editing || selectedRoots.length<3)return;
    const size=axis==='x'?'w':'h';
    const ordered=selectedRoots.map(object=>({object,box:bounds(object)}))
      .sort((a,b)=>a.box[axis]-b.box[axis]);
    const first=ordered[0].box,last=ordered[ordered.length-1].box;
    const span=last[axis]+last[size]-first[axis];
    const occupied=ordered.reduce((total,entry)=>total+entry.box[size],0);
    const gap=(span-occupied)/(ordered.length-1);
    let position=first[axis]+first[size]+gap;
    for(const {object,box} of ordered.slice(1,-1)){
      shiftSelectionRoot(object,axis,position-box[axis]);
      position+=box[size]+gap;
    }
    change();menu=undefined;
  }
  function distributeGrid(){
    if(!editing || selectedRoots.length<2)return;
    const entries=selectedRoots.map(object=>({object,box:bounds(object)}))
      .sort((a,b)=>a.box.y-b.box.y || a.box.x-b.box.x);
    const columns=Math.ceil(Math.sqrt(entries.length));
    const widths=Array<number>(columns).fill(0);
    const rows=[];
    for(let i=0;i<entries.length;i+=columns){
      const row=entries.slice(i,i+columns).sort((a,b)=>a.box.x-b.box.x);
      row.forEach(({box},column)=>{widths[column]=Math.max(widths[column],box.w);});
      rows.push(row);
    }
    const origin=enclosure(selectedRoots),gap=24;
    let y=origin.y;
    for(const row of rows){
      let x=origin.x;
      row.forEach(({object,box},column)=>{
        shiftSelectionRoot(object,'x',x-box.x);
        shiftSelectionRoot(object,'y',y-box.y);
        x+=widths[column]+gap;
      });
      y+=Math.max(...row.map(({box})=>box.h))+gap;
    }
    change();menu=undefined;
  }
  let editing = $state(false), inline = $state(''), dirty = $state(false), busy = $state(false);
  let theme = $state(localStorage.getItem('studio-theme') || 'System'), path = $state(''), status = $state('');
  type GitHubAccount={id:number;login:string};
  type OnlineProject={repo:string;branch:string;sha:string;writable:boolean};
  type DiscoveredProject=Pick<OnlineProject,'repo'|'writable'>;
  let account=$state<GitHubAccount>(),onlineProject=$state<OnlineProject>();
  const presence=new PagePresence();
  const savedPresenceInterval=Number(localStorage.getItem('tenkivo-presence-seconds'));
  let presenceSeconds=$state([15,30,60].includes(savedPresenceInterval)?savedPresenceInterval:30);
  let modifiedPage=$state('');
  $effect(()=>presence.start(presenceSeconds));
  $effect(()=>{
    if(!editing || modifiedPage!==current)modifiedPage='';
  });
  let signingOut=$state(false);
  const editorsByPage=$derived.by(()=>{
    const pages=new Map<string,PageEditor[]>();
    for(const editor of presence.editors){
      const editors=pages.get(editor.page)??[];
      editors.push(editor);
      pages.set(editor.page,editors);
    }
    return pages;
  });
  $effect(()=>{
    const repo=onlineProject?.repo, branch=onlineProject?.branch, accountId=account?.id;
    const target=repo && branch && accountId && !signingOut
      ? {repo,branch,accountId,page:editing && onlineProject?.writable && modifiedPage===current?current:null}
      : null;
    untrack(()=>presence.setTarget(target));
  });
  function editingNotice(editors:PageEditor[]){
    const names=editors.map(editor=>'@'+editor.login).join(', ');
    return names+(editors.length===1?' is editing this page':' are editing this page');
  }
  let download=$state.raw<Download>();
  const canSaveProject=$derived(!download && !busy && (!onlineProject || !!(account && onlineProject.writable)));
  function refreshOnlineProject(){
    if(!onlineProject || busy || restoringAccount)return;
    if(account)void accessOnline('reload');
    else showGitHubAccount();
  }
  let restoringAccount=$state(isTauri()),restoreAccountError=$state('');
  let restoreSkipped=$state(false), restoreAttempt=0;
  let onlineMode=$state<'open'|'create'|'save'>('open');
  let discoveredProjects=$state<DiscoveredProject[]>([]),discovering=$state(false),discoveryError=$state(''),discoveryPaused=$state(false);
  let discoveryAttempt=0;
  let onlineRepo=$state(localStorage.getItem('studio-online-repo')??'');
  let onlineNewName=$state('');
  let clientId=$state(localStorage.getItem('studio-github-client-id')??'');
  let configuredClientId=$state('');
  let onlineError=$state(''),deviceCode=$state(''),onlineWorking=$state(false);
  let projectCacheBusy=$state(false),projectCacheStatus=$state(''),projectCacheError=$state('');
  let signInTimer:ReturnType<typeof setTimeout>|undefined, signInAttempt=0;
  const onlineIdentity=$derived(account?{id:'github:'+account.id,name:account.login,icon:'🐙'}:undefined);

  async function discoverProjects(){
    if(!account)return;
    const attempt=++discoveryAttempt;
    discovering=true;discoveryError='';discoveryPaused=false;
    try{
      const found=await invoke<DiscoveredProject[]>('online_discover',{requestId:attempt});
      if(attempt===discoveryAttempt)discoveredProjects=found;
    }catch(error){if(attempt===discoveryAttempt)discoveryError=String(error);}
    finally{if(attempt===discoveryAttempt)discovering=false;}
  }

  function stopDiscovery(){
    const requestId=++discoveryAttempt;
    discovering=false;discoveryPaused=true;
    void invoke('online_stop_discovery',{requestId}).catch(()=>{});
  }

  function showGitHubAccount(){
    if(restoringAccount)return;
    onlineError=restoreAccountError;
    ask('GitHub account');
  }

  function showOnline(mode:'open'|'create'|'save'){
    if(restoringAccount)return;
    onlineMode=mode;
    onlineRepo=onlineProject?.repo??onlineRepo;
    if(mode==='create'){onlineNewName='';draftCatalog=[];selectedTagPreset='';}
    onlineError='';
    ask('Online project');
  }
  async function requestSignIn(){
    const id=configuredClientId || clientId.trim();
    const attempt=++signInAttempt;
    clearTimeout(signInTimer);
    onlineWorking=true;onlineError='';restoreAccountError='';deviceCode='';
    try{
      const prompt=await invoke<{user_code:string;interval:number}>('online_sign_in',{clientId:id});
      if(attempt!==signInAttempt)return;
      if(!configuredClientId)localStorage.setItem('studio-github-client-id',id);
      copiedCode=false;deviceCode=prompt.user_code;
      signInTimer=setTimeout(()=>void pollSignIn(attempt),prompt.interval*1000);
    }catch(error){if(attempt===signInAttempt)onlineError=String(error);}
    finally{if(attempt===signInAttempt)onlineWorking=false;}
  }
  let copiedCode=$state(false);
  async function copySignInCode(){
    try{await navigator.clipboard.writeText(deviceCode);copiedCode=true;}
    catch{onlineError='Could not copy the code. Press and hold it to copy manually.';}
  }
  async function pollSignIn(attempt:number){
    try{
      const result=await invoke<{status:'pending';interval:number}|{status:'signed_in';account:GitHubAccount}>('online_poll');
      if(attempt!==signInAttempt)return;
      if(result.status==='pending'){
        signInTimer=setTimeout(()=>void pollSignIn(attempt),result.interval*1000);
      }else{
        commit();typingField=null;
        account=result.account;deviceCode='';
        void discoverProjects();
      }
    }catch(error){if(attempt===signInAttempt){deviceCode='';onlineError=String(error);}}
  }
  async function restoreGitHubAccount(){
    const attempt=++restoreAttempt;
    restoringAccount=true;restoreSkipped=false;restoreAccountError='';
    try{
      const restored=await invoke<GitHubAccount|null>('online_restore');
      if(attempt!==restoreAttempt)return;
      account=restored??undefined;
      if(account){
        commit();typingField=null;
        void discoverProjects();
      }
    }catch(error){if(attempt===restoreAttempt)restoreAccountError=String(error);}
    finally{
      if(attempt===restoreAttempt){
        restoringAccount=false;
        applyProjectOpeningMode();
      }
    }
  }
  function skipGitHubRestore(){
    ++restoreAttempt;
    restoringAccount=false;restoreSkipped=true;
    applyProjectOpeningMode();
  }
  async function signOut(){
    if(onlineWorking || busy)return;
    ++signInAttempt;clearTimeout(signInTimer);deviceCode='';onlineError='';
    onlineWorking=true;
    signingOut=true;
    try{
      await presence.leave();
      await invoke('online_sign_out');
      if(editing && editorId===onlineIdentity?.id){commit();typingField=null;toggleEdit();}
      account=undefined;
      restoreAccountError='';
      if(discovering)stopDiscovery();
      discoveredProjects=[];discoveryPaused=false;discoveryError='';
      if(onlineProject)onlineProject={...onlineProject,writable:false};
    }catch(error){onlineError=String(error);}
    finally{onlineWorking=false;signingOut=false;}
  }
  function projectAttachments(doc:Project){
    const pages=[...doc.pages,...doc.trash??[],...(doc.pageHistory??[]).map(version=>version.page)];
    return pages.flatMap(page=>page.items.flatMap(item=>item.attachment?[item.attachment]:[]));
  }
  function checkOnlineAttachments(doc:Project){
    if(projectAttachments(doc).some(attachment=>!attachment.shared))
      throw Error('This document contains local file paths, including possible entries in page history. Online projects require shared attachments.');
  }
  async function compactSaveDocument(doc:Project, target:string, repo?:string){
    const attachments=new Map<string,Attachment>();
    for(const page of [...doc.pages,...doc.trash??[],...(doc.pageHistory??[]).map(v=>v.page)]){
      for(const item of page.items){
        if(item.kind!=='Image' || !item.source?.startsWith('data:image/'))continue;
        const source=item.source;
        let attachment=attachments.get(source);
        if(!attachment){
          const end=source.indexOf(',');
          const mime=source.slice(5,source.indexOf(';'));
          if(end<0)throw Error('Invalid embedded image.');
          const parts:Uint8Array<ArrayBuffer>[]=[];
          for(let offset=end+1;offset<source.length;offset+=65536){
            const chunk=atob(source.slice(offset,offset+65536));
            parts.push(Uint8Array.from(chunk,c=>c.charCodeAt(0)));
          }
          attachment=await writeCanvasImage(new Blob(parts,{type:mime}),target,repo);
          attachments.set(source,attachment);
        }
        item.attachment=attachment;
        delete item.source;
      }
    }
    return doc;
  }
  function snapshotForSave(){
    sampleMemory(3);
    commit();typingField=null;
    const pageHistory=checkpointPages();
    const document=shareSnapshot({...project,pageHistory});
    return {pageHistory,document,revision:revisions[revision]};
  }
  function acceptSaved(snapshot:ReturnType<typeof snapshotForSave>){
    const {pageHistory,revision:saving}=snapshot;
    project.pageHistory=pageHistory;
    savedRevision={...saving,doc:{...saving.doc,pageHistory}};
    dirty=pending || revisions[revision]!==saving;
    if(revisions[revision]===saving)revisions[revision]=savedRevision;
  }
  async function accessOnline(action:'open'|'save'|'reload'|'create',selectedRepo?:string,selectedBranch?:string){
    if(onlineWorking || busy || !account || (androidViewer && (action==='save' || action==='create')))return;
    const repo=action==='reload' ? onlineProject?.repo : selectedRepo??onlineRepo.trim();
    if(!repo || (action==='save' && (welcome || onlineProject)))return;
    const newName=onlineNewName.trim();
    if(action==='create' && (!newName || invalidDraftTags()))return;
    if(action!=='save' && !await confirmUnsaved(action))return;
    const wasEditing=editing;
    onlineWorking=true;busy=true;onlineError='';
    try{
      if(action==='create'){
        const document=JSON.stringify({version:1,name:newName,catalog:saveDraftTags(),pages:[page('Overview')] } satisfies Project);
        const saved=await invoke<{sha:string;branch:string}>('online_save',{repo,branch:null,sha:null,document});
        await load(document,'',{repo,...saved,writable:true});
        onlineNewName='';
        status='Online project created · '+repo;
        void discoverProjects();
      }else if(action==='save'){
        const snapshot=snapshotForSave();
        editing=false;
        const doc=snapshot.document;
        const copies=new Map<string,Attachment>();
        for(const page of [...doc.pages,...doc.trash??[],...(doc.pageHistory??[]).map(v=>v.page)]){
          for(const item of page.items){
            const a=item.attachment;
            if(item.kind!=='Image' || !a?.local || a.shared)continue;
            let shared=copies.get(a.path);
            if(!shared){
              const file=await invoke<string>('clipboard_attachment_path',{project:path,attachment:a});
              shared=await invoke<Attachment>('stage_online_attachment',{repo,path:file});
              copies.set(a.path,shared);
            }
            item.attachment=shared;
          }
        }
        await compactSaveDocument(doc,'',repo);
        checkOnlineAttachments(doc);
        if(revisions[revision]!==snapshot.revision || pending)throw Error('Project changed. Please save again.');
        const saved=await invoke<{sha:string;branch:string}>('online_save',{repo,branch:null,sha:null,document:JSON.stringify(doc)});
        onlineProject={repo,...saved,writable:true};path='';
        saveProjectView();
        rememberOnlineProject(onlineProject);
        if(wasEditing && onlineIdentity)editorId=onlineIdentity.id;
        if(revisions[revision]===snapshot.revision && !pending){project=doc;resetEdits(true);}else acceptSaved(snapshot);
        status='Project saved online · '+repo;
        void discoverProjects();
      }else{
        await startProjectTransition(action==='reload'?'Refreshing project…':'Opening project…');
        const {document,...remote}=await invoke<Omit<OnlineProject,'repo'> & {document:string}>('online_open',{repo,branch:action==='reload'?onlineProject?.branch:selectedBranch??null});
        await startOnlineLoad(document,{repo,...remote});
        status='Online project opened · '+repo;
      }
      onlineRepo=repo;
      localStorage.setItem('studio-online-repo',repo);
      if(dialogType==='Online project')dialog.close();
    }catch(error){
      onlineError=String(error);
      recordError('Online project · '+action,error);
      if(!dialog.open){if(welcome)welcomeError=onlineError;else status=onlineError;}
    }
    finally{if(action==='save')editing=wasEditing;onlineWorking=false;busy=false;projectTransition='';}
  }
  async function saveAsLocal(copyOnly=false){
    if(download)return;
    if(busy || !onlineProject)return;
    const repo=onlineProject.repo;
    const wasEditing=editing;
    busy=true;onlineError='';
    try{
      const destination=await save({defaultPath:project.name+'.tkv',filters:fileFilters});
      if(destination){
        const snapshot=snapshotForSave();
        if(!copyOnly)editing=false;
        const doc=await compactSaveDocument(snapshot.document,destination);
        const document=await invoke<string>('save_online_project_locally',{repo,path:destination,document:JSON.stringify(doc)});
        if(copyOnly){status='Local recovery copy saved';return;}
        editing=false;
        project=JSON.parse(document) as Project;
        resetEdits(true);
        path=destination;onlineProject=undefined;rememberProject(destination);
        saveProjectView();
        status='Project saved locally';
      }
    }catch(error){recordError('Save as local',error);status=String(error);}
    finally{editing=wasEditing;busy=false;}
  }
  async function manageProjectCache(action:'open'|'clear'){
    const repo=onlineProject?.repo;
    if(!repo || projectCacheBusy)return;
    projectCacheBusy=true;projectCacheStatus='';projectCacheError='';
    try{
      if(action==='open'){
        await invoke('open_project_cache',{repo});
      }else if(await confirm('Clear downloaded files from this device? Tenkivo will download them again when needed.')){
        const removed=await invoke<number>('clear_project_cache',{repo});
        projectCacheStatus=removed===0?'The cache was already empty.':'Project cache cleared.';
      }
    }catch(error){projectCacheError=String(error);}
    finally{projectCacheBusy=false;}
  }
  let fileDialog:HTMLDialogElement, incoming=$state<string[]>([]), copying=$state(false), importError=$state(''), playing=$state('');
  let dropAt={x:0,y:0};
  const isTextFile=(name:string)=>/\.(md|txt)$/i.test(name);
  function linkedTextKey(id:string){return projectViewKey(true)+':text-file:'+id;}
  function localTextSource(note:Item):Attachment|undefined{
    if(note.attachment)return note.attachment;
    if(!onlineProject || !note.markdown || note.markdownBaseline===undefined)return;
    const file=localStorage.getItem(linkedTextKey(note.id));
    if(file)return {path:file,local:false,folder:false};
  }
  function offerFiles(paths:string[],x:number,y:number){
    if(!editing){status=readHint;return;}
    if(!paths.length || document.querySelector('dialog[open]'))return;
    if(onlineProject && !paths.some(isTextFile)){
      void importOnlineFiles(onlineProject.repo,paths,x,y);
      return;
    }
    incoming=paths;dropAt={x,y};importError='';fileDialog.showModal();
  }
  async function confirmOnlineFile(name:string,bytes:number){
    return bytes<=5*1024*1024 || await confirm(name+' ('+(bytes/(1024*1024)).toFixed(1)+' MiB) will be shared at its original size. Add this file?');
  }
  async function importOnlineFiles(repo:string,paths:string[],x:number,y:number,copyText=true){
    const owner=project,sourcePage=current;
    const stillEditing=()=>project===owner && current===sourcePage && editing && onlineProject?.repo===repo;
    let failure='';
    for(const [index,file] of paths.entries()){
      const name=file.split(/[\\/]/).at(-1)??'File';
      try{
        const bytes=await invoke<number>('online_attachment_size',{path:file});
        if(!stillEditing())return;
        if(!await confirmOnlineFile(name,bytes))continue;
        if(!stillEditing())return;
        const left=x+index*18,top=y+index*18;
        if(isTextFile(name)){
          const body=await invoke<string>('read_markdown',{project:'',attachment:{path:file,local:false,folder:false}});
          const attachment=copyText?await invoke<Attachment>('stage_markdown',{repo,name,body}):undefined;
          if(!stillEditing())return;
          const note=add('Note',{name,attachment,body,markdown:true,markdownBaseline:body,x:left,y:top});
          if(note && !copyText)localStorage.setItem(linkedTextKey(note.id),file);
        }else if(/\.(png|jpg|jpeg|gif|webp)$/i.test(name)){
          const attachment=await invoke<Attachment>('stage_online_attachment',{repo,path:file});
          if(!stillEditing())return;
          const src=await invoke<string>('read_embedded_image',{path:file});
          const img=new Image();
          img.src=src;
          await img.decode();
          const w=Math.min(360,img.naturalWidth),h=w*img.naturalHeight/img.naturalWidth+32;
          img.removeAttribute('src');
          if(!stillEditing())return;
          add('Image',{name,attachment,w,h,department:'Art',x:left,y:top});
        }else{
          const attachment=await invoke<Attachment>('stage_online_attachment',{repo,path:file});
          if(!stillEditing())return;
          const media=mediaKind(attachment);
          add('Attachment',{name:attachment.path,attachment,department:'Design',x:left,y:top,
            w:media==='video'?360:media==='audio'?300:230,h:media==='video'?240:media==='audio'?120:100});
        }
      }catch(error){failure='Could not add '+name+'. '+String(error);}
    }
    if(failure && stillEditing())status=failure;
  }
  async function attach(local:boolean){
    if(copying)return;copying=true;
    try{
      if(onlineProject){
        const files=[...incoming],repo=onlineProject.repo;
        fileDialog.close();
        await importOnlineFiles(repo,files,dropAt.x,dropAt.y,local);
        return;
      }
      if(local && !path){await saveFile();if(!path){importError='Save the project to choose where its assets will live.';return;}}
      const items=await invoke<{name:string;image:boolean;attachment:Attachment}[]>('import_attachments',{project:path,paths:[...incoming],local});
      for(const [i,v] of items.entries()){
        if(!v.attachment.folder && isTextFile(v.name)){
          const body=await invoke<string>('read_markdown',{project:path,attachment:v.attachment});
          add('Note',{name:v.name,attachment:v.attachment,body,markdown:true,markdownBaseline:body,x:dropAt.x+i*22,y:dropAt.y+i*22});
          continue;
        }
        const media=mediaKind(v.attachment);
        add(v.image?'Image':'Attachment',{name:v.name,attachment:v.attachment,department:v.image?'Art':'Design',
          x:dropAt.x+i*22,y:dropAt.y+i*22,w:media==='video'?360:v.image || media==='audio'?300:230,
          h:media==='video'?240:v.image?200:media==='audio'?120:100});
      }
      fileDialog.close();
    }catch(err){importError=String(err);}finally{copying=false;}
  }
  let insertAt:{x:number;y:number}|undefined,linkPage=$state(''),linkUrl=$state('');
  const placeholderPresets=[[256,256],[512,512],[1024,1024],[2048,2048],[512,256],[1024,512],[1920,1080],[1080,1920]];
  let placeholderWidth=$state<number|undefined>(512),placeholderHeight=$state<number|undefined>(512);
  let placeholderText=$state(''),placeholderWorking=$state(false),placeholderError=$state('');
  function validTextureSize(value:number|undefined):value is number{
    return value!==undefined && Number.isInteger(value) && value>=1 && value<=4096;
  }
  async function createImagePlaceholder(){
    if(!editing || placeholderWorking || !validTextureSize(placeholderWidth) || !validTextureSize(placeholderHeight))return;
    const owner=project,page=board,position=insertAt;
    placeholderWorking=true;placeholderError='';
    try{
      const file=await renderImagePlaceholder(placeholderWidth,placeholderHeight,placeholderText.trim(),tenkivoIcon);
      if(!dialog.open || dialogType!=='Image placeholder' || !editing || project!==owner || board!==page)return;
      dialog.close();
      await importImages([file],position?.x,position?.y);
    }catch(error){recordError('Image placeholder',error);placeholderError=String(error);}
    finally{placeholderWorking=false;}
  }
  function canvasMenu(e:MouseEvent){
    e.preventDefault();e.stopPropagation();focusArea='canvas';
    menu={canvas:true,x:e.clientX,y:e.clientY,point:worldPoint(e)};
  }
  async function insert(kind:string){
    if(!editing)return;
    insertAt=menu?.point;menu=undefined;
    if(kind==='Drawing'){drawingMode=true;ids=[];inline='';return;}
    if(kind==='Note' || kind==='Frame' || kind==='Table'){add(kind,insertAt);return;}
    if(kind==='Page link'){linkPage=project.pages.find(p=>p.id!==current)?.id??current;ask('Add page link');return;}
    if(kind==='Web link'){linkUrl='';ask('Add web link');return;}
    if(kind==='Image placeholder'){
      placeholderWidth=512;placeholderHeight=512;placeholderText='';placeholderError='';
      ask('Image placeholder');return;
    }
    if(!isTauri()){imageInput.click();return;}
    try{
      const value=await open({multiple:true,directory:kind==='Folder',filters:kind==='Image'?[{name:'Images',extensions:['png','jpg','jpeg','gif','webp']}]:undefined});
      if(value)offerFiles(value,insertAt?.x??(width/2-tx)/zoom,insertAt?.y??(height/2-ty)/zoom);
    }catch(err){recordError('Choose resource',err);status=String(err);}
  }
  async function openResource(o:Item){
    try{if(o.attachment)await invoke('open_attachment',{project:path,attachment:await materializeAttachment(o.attachment,onlineProject?.repo)});
      else if(o.url && isTauri())await invoke('open_web',{url:o.url});
      else if(o.url)window.open(o.url,'_blank','noopener,noreferrer');
    }catch(err){status='Could not open '+o.name+'. '+String(err);}
  }
  async function revealAttachment(o:Item){
    const source=localTextSource(o);
    if(!source)return;
    try{await invoke('reveal_attachment',{project:path,attachment:await materializeAttachment(source,onlineProject?.repo)});}
    catch(error){status='Could not show the attachment in its folder. '+String(error);}
  }
  let copyingItem=$state('');
  async function changeNoteFile(note:Item,detach:boolean){
    if(note.kind!=='Note' || !editing || copyingItem || busy)return;
    const owner=project,page=board,repo=onlineProject?.repo;
    const ready=()=>project===owner && editing && owner.pages.includes(page) && page.items.includes(note);
    copyingItem=note.id;
    try{
      if(detach){
        // A write already started on blur may finish after this click.
        await markdownWrites.get(note)?.catch(()=>{});
        if(!ready() || !localTextSource(note))return;
        delete note.attachment;
        delete note.markdownBaseline;
        change();status='File detached. The text is kept in this note.';
        return;
      }
      if(!repo && !path){await saveFile();if(!path || !ready())return;}
      const body=note.body;
      const markdown=!!note.markdown && !/\.txt$/i.test(note.name) || /\.md$/i.test(note.name);
      const suffix=markdown?'.md':'.txt';
      const stem=note.name.replace(/\.(md|txt)$/i,'').replace(/[<>:"/\\|?*\x00-\x1f]/g,'_').trim().slice(0,100) || 'Note';
      const name=(/^(con|prn|aux|nul|conin\$|conout\$|com[0-9]|lpt[0-9])(\.|$)/i.test(stem)?'_':'')+stem+suffix;
      const attachment=repo
        ? await invoke<Attachment>('stage_markdown',{repo,name,body})
        : await invoke<Attachment>('create_note_file',{project:path,markdown,body});
      if(!ready())return;
      note.attachment=attachment;note.markdownBaseline=body;
      change();status=repo?'Project file ready. Save to upload it to GitHub.':'Project file created.';
    }catch(error){status='Could not change the note file. '+String(error);recordError('Note file',error);}
    finally{copyingItem='';}
  }
  async function copyToProject(o:Item){
    const original=o.attachment, owner=project, page=board;
    if(!editing || copyingItem || !original || original.local)return;
    copyingItem=o.id;
    try{
      if(!path){await saveFile();if(!path || project!==owner)return;}
      const [copy]=await invoke<{attachment:Attachment}[]>('import_attachments',{
        project:path,paths:[original.path],local:true
      });
      if(project!==owner || !editing || !owner.pages.includes(page) || !page.items.includes(o) || o.attachment!==original)return;
      if(!copy?.attachment.local)throw Error('The project copy could not be created.');
      o.attachment=copy.attachment;change();status='Attachment copied to project.';
    }catch(error){status='Could not copy attachment. '+String(error);}
    finally{copyingItem='';}
  }
  async function relink(o:Item){
    const previous=localTextSource(o),stored=o.attachment,owner=project,sourcePage=board,repo=onlineProject?.repo;
    if(!previous)return;
    try{
      const file=await open({directory:previous.folder});
      if(!file)return;
      const markdown=o.kind==='Note'?await invoke<string>('read_markdown',{project:'',attachment:{path:file,local:false,folder:false}}):undefined;
      let replacement:Attachment;
      if(previous.shared && repo){
        const bytes=await invoke<number>('online_attachment_size',{path:file});
        if(!await confirmOnlineFile(file.split(/[\\/]/).at(-1)??'File',bytes))return;
        replacement=await invoke<Attachment>('stage_online_attachment',{repo,path:file});
      }else replacement={...previous,path:file,local:false};
      if(project!==owner || !editing || !owner.pages.includes(sourcePage) || !sourcePage.items.includes(o) || o.attachment!==stored)return;
      if(!stored && repo)localStorage.setItem(linkedTextKey(o.id),file);else o.attachment=replacement;
      if(markdown!==undefined){editBody(o,markdown);o.markdownBaseline=markdown;}
      change();
    }catch(error){status='Could not replace the attachment. '+String(error);}
  }
  function insertUrl(text:string,x?:number,y?:number){
    if(folderIndex)return false;
    const u=webAddress(text);if(!u)return false;
    if(!editing){status=readHint;return true;}
    const owner=board,video=videoId(u.href);
    const o=add('Web link',{url:u.href,name:video?'YouTube video':u.hostname,w:video?360:280,h:video?252:145,...(x!==undefined && y!==undefined?{x,y}:{})});
    if(o && isTauri()){
      void invoke<[string,string]>('web_preview',{url:u.href}).then(([title,description])=>{
        const entry=owner.items.find(v=>v.id===o.id);
        if(!entry || !project.pages.includes(owner))return;
        if(title && entry.name===o.name)entry.name=title;
        if(description)entry.body=description;
        if(title || description)change();
      }).catch(()=>{});
    }
    return true;
  }
  // Events: 0 heartbeat, 1 paste, 2 image stored, 3 save, 4 recovery, 5 navigation, 6 import.
  function sampleMemory(event:number,bytes=0){
    if(!isTauri() || androidViewer)return;
    const heap=(performance as Performance & {memory?:{usedJSHeapSize:number;jsHeapSizeLimit:number}}).memory;
    const images=document.querySelectorAll<HTMLImageElement>('.image-content img');
    let pixels=0;
    for(const image of images)pixels+=image.naturalWidth*image.naturalHeight;
    void rawInvoke('memory_sample',{event,metrics:[heap?.usedJSHeapSize??0,heap?.jsHeapSizeLimit??0,
      images.length,pixels,revisions.length,project.pageHistory?.length??0,bytes,Number(!!onlineProject)]}).catch(()=>{});
  }
  async function storeImage(file:File):Promise<Pick<Item,'source'|'attachment'>>{
    if(!isTauri() || (!path && !onlineProject))return {source:await readImageFile(file)};
    return {attachment:await writeCanvasImage(file,path,onlineProject?.repo)};
  }
  async function writeCanvasImage(image:Blob,target:string,repo?:string){
    const header=JSON.stringify([target,repo??null,image.type])+'\n';
    const payload=await new Blob([header,image]).arrayBuffer();
    const attachment=await rawInvoke<Attachment>('store_canvas_image',payload);
    sampleMemory(2,image.size);
    return attachment;
  }
  let pastingImages=false;
  async function pasteImages(images:File[],replacement:Item|undefined,point?:{x:number;y:number}){
    if(pastingImages){status='An image paste is already in progress.';return;}
    pastingImages=true;sampleMemory(1,images.reduce((n,f)=>n+f.size,0));
    try{
      if(replacement && images.length===1)await replaceImage(replacement,images[0]);
      else await importImages(images,point?.x,point?.y,true);
    }finally{pastingImages=false;}
  }
  function pasteCanvasContent(text:string,images:File[],point?:{x:number;y:number}){
    if(!images.length && !text.trim())return false;
    if(!editing){status=readHint;return true;}
    if(!images.length && pageClipboard && text===pageClipboard.token){
      void pastePage(focusArea==='tree' || board.folder?project.pages.find(p=>p.id===pageAnchor)??board:undefined);return true;
    }
    if(folderIndex)return false;
    if(images.length){
      const replacement=ids.length===1 && active?.kind==='Image'?active:undefined;
      void pasteImages(images, replacement, point);
    }
    else if(canvasClipboard && text===canvasClipboard.token)void pasteObjects(point);
    else if(!insertUrl(text,point?.x,point?.y))add('Note',{...point,body:text,markdown:looksLikeMarkdown(text)});
    return true;
  }
  function paste(e:ClipboardEvent){
    if(canvasClipboardBlocked(e.target) || !e.clipboardData)return;
    const data=e.clipboardData;
    const images=[...data.files].filter(file=>file.type.startsWith('image/'));
    const text=data.getData('text/markdown') || data.getData('text/plain') || data.getData('text/uri-list').split(/\r?\n/).find(line=>line && !line.startsWith('#')) || '';
    if(pasteCanvasContent(text,images))e.preventDefault();
  }
  async function pasteFromMenu(point?:{x:number;y:number}){
    menu=undefined;
    const owner=project,currentPage=current;
    try{
      const clipboard=navigator.clipboard;
      const items=await clipboard.read?.().catch(()=>[])??[];
      const images:File[]=[];
      for(const item of items){
        const format=item.types.find(type=>['image/png','image/jpeg','image/gif','image/webp'].includes(type));
        if(format)images.push(new File([await item.getType(format)],'Clipboard image',{type:format}));
      }
      const text=images.length?'':await clipboard.readText();
      if(owner===project && currentPage===current)pasteCanvasContent(text,images,point);
    }catch{
      if(owner===project && currentPage===current)status='Use Ctrl+V or Command+V to paste clipboard content.';
    }
  }
  let zoom = $state(1), tx = $state(30), ty = $state(40), width = $state(800), height = $state(600);
  let viewport=$state<HTMLDivElement>(null!), imageInput: HTMLInputElement, fileInput: HTMLInputElement, dialog: HTMLDialogElement;
  let dialogType = $state(''), name = $state('');
  let filters = $state<Department[]>([]), drag: {x:number;y:number;tx:number;ty:number;objects:{o:Item;x:number;y:number}[];pan:boolean} | undefined;
  const catalog=$derived(project.catalog??defaultCatalog);
  const departments=$derived(catalog.map(d=>d.id));
  const colors=$derived(Object.fromEntries(catalog.map(d=>[d.id,d.color])));
  const names=$derived(Object.fromEntries(catalog.map(d=>[d.id,d.name])));
  let draftName=$state(''),draftDescription=$state(''),draftCatalog=$state<typeof defaultCatalog>([]);
  let selectedTagPreset=$state<keyof typeof tagPresets|''>('');
  let excludedPresetTags=$state<string[]>([]);
  const presetPreview=$derived(selectedTagPreset?availablePresetTags(draftCatalog,selectedTagPreset):[]);
  const selectedPresetTags=$derived(presetPreview.filter(name=>!excludedPresetTags.includes(name)));
  function applyTagPreset(){
    if(!selectedTagPreset || !selectedPresetTags.length)return;
    draftCatalog=addTagPreset(draftCatalog,selectedTagPreset,selectedPresetTags);
    selectedTagPreset='';
  }
  function moveDraftTag(index:number, offset:number){
    const destination=index+offset;
    if(destination<0 || destination>=draftCatalog.length)return;
    const reordered=[...draftCatalog];
    const [tag]=reordered.splice(index,1);
    reordered.splice(destination,0,tag);
    draftCatalog=reordered;
  }
  let draggedTag=$state('');
  let tagDropTarget=$state('');
  function trackTagDrop(event:PointerEvent){
    if(!draggedTag)return;
    tagDropTarget=document.elementFromPoint(event.clientX,event.clientY)
      ?.closest<HTMLElement>('[data-draft-tag]')?.dataset.draftTag??'';
  }
  function clearTagDrag(){draggedTag='';tagDropTarget='';}
  function finishTagDrag(event:PointerEvent){
    trackTagDrop(event);
    const source=draftCatalog.findIndex(tag=>tag.id===draggedTag);
    const target=draftCatalog.findIndex(tag=>tag.id===tagDropTarget);
    if(source!==-1 && target!==-1 && source!==target)moveDraftTag(source,target-source);
    clearTagDrag();
  }
  let pickingColor=$state(false);
  const screenPicker=(window as Window & {EyeDropper?: new()=>{open():Promise<{sRGBHex:string}>}}).EyeDropper;
  const windowsColorPicker=isTauri() && /Windows/i.test(navigator.userAgent);
  async function pickScreenPixel(apply:(color:string)=>void){
    if(pickingColor)return;
    pickingColor=true;
    try{
      const color=windowsColorPicker
        ? await invoke<string|null>('pick_screen_color')
        : screenPicker ? (await new screenPicker().open()).sRGBHex : null;
      if(color)apply(color);
    }catch(error){
      if(!(error instanceof DOMException && error.name==='AbortError')){
        recordError('Screen color picker',error);status=String(error);
      }
    }finally{pickingColor=false;}
  }
  function positionColorPopup(event:MouseEvent,pickerId:string){
    const popup=document.getElementById(pickerId);
    const anchor=(event.currentTarget as HTMLElement).getBoundingClientRect();
    if(!popup)return;
    popup.style.left=Math.max(8,Math.min(anchor.left,window.innerWidth-218))+'px';
    const below=anchor.bottom+275<=window.innerHeight || anchor.top<275;
    popup.style.top=below?anchor.bottom+4+'px':'auto';
    popup.style.bottom=below?'auto':window.innerHeight-anchor.top+4+'px';
  }
  function invalidDraftTags(){return draftCatalog.some(tag=>!tag.name.trim());}
  function saveDraftTags(){return draftCatalog.map(tag=>({...tag,name:tag.name.trim()}));}
  const userIcons=['👤','🦊','🐻','🐱','🐼','🐙','🌙','🌿','🎨','🎧'];
  let draftUsers=$state<ProjectUser[]>([]), editorId=$state('');
  let pickerUsers=$state<ProjectUser[]>([]), selectedUser=$state(''),registering=$state(false);
  let userName=$state(''),userIcon=$state(userIcons[0]);
  let editor=$derived(editorId===onlineIdentity?.id?onlineIdentity:project.users?.find(u=>u.id===editorId));
  let commentItem=$state<Item|Page>(), threadId=$state(''), draftComment=$state('');
  const reader=$derived(onlineProject?onlineIdentity:editor??lastLocalEditor([...(onlineIdentity?[onlineIdentity]:[]),...project.users??[]])??onlineIdentity);
  const readKey=$derived('tenkivo-read-comments:'+JSON.stringify([onlineProject?.repo??(path||project.pages[0]?.id),reader?.id??'guest']));
  let receiptVersion=$state(0);
  const receipts=$derived.by(()=>{
    void receiptVersion;
    try{return new Set<string>(JSON.parse(localStorage.getItem(readKey)??'[]'));}catch{return new Set<string>();}
  });
  function unread(t:CommentThread){return t.messages.filter(m=>m.user!==reader?.id && !receipts.has(m.id)).length;}
  function unreadComments(o:Item|Page){return (o.threads??[]).reduce((count,t)=>count+unread(t),0);}
  function viewThread(t:CommentThread){
    threadId=t.id;draftComment='';
    if(unread(t)){
      localStorage.setItem(readKey,JSON.stringify([...new Set([...receipts,...t.messages.map(m=>m.id)])]));
      receiptVersion++;
    }
  }
  function showComments(o:Item|Page, selected?:CommentThread|null){
    menu=undefined;commentItem=o;threadId='';draftComment='';ask('Conversations');
    if(selected===null)return;
    const t=selected??o.threads?.find(t=>unread(t))??o.threads?.find(t=>!t.archived)??o.threads?.[0];
    if(t)viewThread(t);
  }
  function groupComments(messages:CommentThread['messages']){
    const groups:CommentThread['messages'][]=[];
    for(const message of messages){
      const lastGroup=groups.at(-1);
      const first=lastGroup?.[0];
      if(lastGroup && first?.user===message.user && Math.floor(first.time/60_000)===Math.floor(message.time/60_000)){
        lastGroup.push(message);
      }else groups.push([message]);
    }
    return groups;
  }
  function postComment(){
    if(!editing || !editor || !commentItem || !draftComment.trim())return;
    const message={id:crypto.randomUUID(),user:editor.id,author:editor.name,icon:editor.icon,text:draftComment.trim(),time:Date.now()};
    const t=commentItem.threads?.find(t=>t.id===threadId);
    if(t?.archived)return;
    if(t)t.messages.push(message);
    else{
      threadId=crypto.randomUUID();
      commentItem.threads=[...commentItem.threads??[],{id:threadId,archived:false,messages:[message]}];
    }
    change();draftComment='';
  }
  function normalizeName(value:string){return value.trim().toLowerCase();}
  let validUsers=$derived(draftUsers.every(u=>u.name.trim()) && new Set(draftUsers.map(u=>normalizeName(u.name))).size===draftUsers.length);
  let validRegistration=$derived(userName.trim()!=='' && !project.users?.some(u=>normalizeName(u.name)===normalizeName(userName)));
  function recentEditors():string[]{
    try{const ids:unknown=JSON.parse(localStorage.getItem('studio-recent-editors')??'[]');return Array.isArray(ids)?ids.filter(id=>typeof id==='string'):[];}
    catch{return [];}
  }
  function lastLocalEditor(users:ProjectUser[]){
    const saved=path?localStorage.getItem('studio-project-editor:'+path):null;
    if(saved)return users.find(user=>user.id===saved);
    // Older versions only remembered a shared list. Local profile IDs can be matched to this project.
    return recentEditors()
      .filter(id=>!path || project.users?.some(user=>user.id===id))
      .map(id=>users.find(user=>user.id===id)).find(Boolean);
  }
  function applyProjectOpeningMode(){
    if(androidViewer || download)return;
    if(!openingEditPending || restoringAccount)return;
    openingEditPending=false;
    if(welcome || editing || projectOpeningMode!=='edit')return;
    selectEditor(true);
  }
  function selectEditor(automatic=false){
    if(androidViewer || download)return;
    if(onlineProject && !onlineIdentity){showGitHubAccount();return;}
    if(onlineProject && !onlineProject.writable){status='Reload the project after signing in with write access.';return;}
    const users=[...(onlineIdentity?[onlineIdentity]:[]),...project.users??[]];
    const last=onlineProject?undefined:lastLocalEditor(users);
    const automaticEditor=last??onlineIdentity??(users.length===1?users[0]:undefined);
    const preferred=onlineProject?onlineIdentity:automatic?automaticEditor:undefined;
    if(preferred){
      editorId=preferred.id;editing=true;
      if(status===readHint)status='';
      return;
    }
    pickerUsers=last?[last,...users.filter(u=>u.id!==last.id)]:[...users];
    selectedUser=pickerUsers[0]?.id??'';registering=!users.length;userName='';userIcon=userIcons[0];ask('Select editing user');
    if(!registering)void tick().then(()=>{
      if(dialog.open && dialogType==='Select editing user' && !registering)
        dialog.querySelector<HTMLSelectElement>('.user-picker select')?.focus();
    });
  }
  function confirmSelectedUser(e:KeyboardEvent){
    if(registering || !selectedUser || e.key!=='Enter' || e.isComposing || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey)return;
    if(!(e.target instanceof HTMLSelectElement))return;
    e.preventDefault();
    if(!e.repeat)enterEditing();
  }
  function enterEditing(){
    if(registering){
      if(!validRegistration)return;
      const user={id:crypto.randomUUID(),name:userName.trim(),icon:userIcon};
      project.users=[...project.users??[],user];selectedUser=user.id;change();
    }
    if(selectedUser!==onlineIdentity?.id && !project.users?.some(u=>u.id===selectedUser))return;
    editorId=selectedUser;editing=true;
    if(path && !onlineProject)localStorage.setItem('studio-project-editor:'+path,editorId);
    localStorage.setItem('studio-recent-editors',JSON.stringify([editorId,...recentEditors().filter(id=>id!==editorId)]));
    if(status===readHint)status='';
    dialog.close();
  }
  let section=$state(''), priorDepartments:typeof defaultCatalog=[],priorUsers:ProjectUser[]=[];
  function openSection(value:string){
    selectedTagPreset='';priorDepartments=$state.snapshot(draftCatalog);priorUsers=$state.snapshot(draftUsers);section=value;
  }
  function leaveSection(apply:boolean){
    if(!apply){draftCatalog=priorDepartments;draftUsers=priorUsers;}
    else if(dialogType==='Project settings' && editing){applyOptions(false);}
    section='';
  }
  function projectOptions(){section='';
    projectCacheStatus='';projectCacheError='';
    draftUsers=(project.users??[]).map(u=>({...u}));draftName=project.name;draftDescription=project.description??'';draftCatalog=catalog.map(d=>({...d}));ask('Project settings');
  }
  function applyOptions(close=true){
    if(!editing || !validUsers || !draftName.trim() || invalidDraftTags())return;
    const allowed=new Set(draftCatalog.map(d=>d.id));
    for(const p of [...project.pages,...project.trash??[]]){
      if(p.departments)p.departments=p.departments.filter(id=>allowed.has(id));
      for(const o of p.items){
        if(!allowed.has(o.department))o.department='';
        if(o.departments)o.departments=o.departments.filter(id=>allowed.has(id));
      }
    }
    if(!onlineProject)project.users=draftUsers.map(u=>({...u,name:u.name.trim()}));
    project.name=draftName.trim();project.description=draftDescription.trim();
    project.catalog=saveDraftTags();setFilters(filters.filter(id=>allowed.has(id)));change();if(close)dialog.close();
  }
  let visible = $derived(board.items.filter(o=>{
    const b=bounds(o);
    return (matchesTags(itemTags(o),filters)) && b.x*zoom+tx<width && (b.x+b.w)*zoom+tx>0 && b.y*zoom+ty<height && (b.y+b.h)*zoom+ty>0;
  }));
  let treeDrop = $state(''), draggingPage=$state('');
  let frameOnly=$state('');
  let pageTags=$derived.by(()=>{
    const map=new Map<string,Department[]>();
    for(const {p} of treeRows(project.pages))map.set(p.id,p.departments??map.get(p.parentId??'')??[]);
    return map;
  });
  function matchesTags(tags:Department[],filter:Department[]){return !filter.length || tags.some(tag=>filter.includes(tag));}
  function itemTags(o:Item,pageId=current){return o.inheritDepartment?pageTags.get(pageId)??[]:(o.departments??(departments.includes(o.department)?[o.department]:[]));}
  function toggleObjectTag(id:string,enabled:boolean){
    if(!editing)return;
    for(const o of picked){
      const tags=itemTags(o);
      o.departments=enabled?[...new Set([...tags,id])]:tags.filter(d=>d!==id);
      o.inheritDepartment=false;o.department=o.departments[0]??'';
    }
    change();
  }
  function inheritTags(enabled:boolean){
    if(!editing)return;
    for(const o of picked){
      if(!enabled){o.departments=[...itemTags(o)];o.department=o.departments[0]??'';}
      o.inheritDepartment=enabled;
    }
    change();
  }
  let pageRows=$derived.by(()=>{
    const rows=treeRows(project.pages),keep=new Set<string>();
    for(const {p} of [...rows].reverse())if(matchesTags(pageTags.get(p.id)??[],filters) || keep.has(p.id)){keep.add(p.id);if(p.parentId)keep.add(p.parentId);}
    return rows.filter(({p})=>keep.has(p.id));
  });
  let collapsedBranches=$state.raw(new Set<string>());
  const branchesWithChildren=$derived(new Set(pageRows.map(({p})=>p.parentId)));
  const visiblePageRows=$derived.by(()=>{
    let collapsedDepth=Infinity;
    return pageRows.filter(({p,depth})=>{
      if(depth>collapsedDepth)return false;
      collapsedDepth=collapsedBranches.has(p.id)?depth:Infinity;
      return true;
    });
  });
  function toggleBranch(id:string){
    const next=new Set(collapsedBranches);
    if(!next.delete(id))next.add(id);
    collapsedBranches=next;
    saveProjectView();
  }
  let folderCanvas=$state('');
  const folderIndex=$derived(!!board?.folder && folderCanvas!==current);
  function convertPage(target:Page){
    if(!editing)return;
    menu=undefined;
    target.folder=!target.folder;
    if(target.id===current){stopDrawing();ids=[];inline='';selectedConnection='';folderCanvas='';}
    change();
  }
  function newPage(parent?:Page){
    pageParent=parent?.id;
    createAsFolder=false;
    ask('New page');
  }
  function togglePageTag(p:Page,id:string,on:boolean){
    const tags=pageTags.get(p.id)??[];
    p.departments=on?[...new Set([...tags,id])]:tags.filter(d=>d!==id);change();
  }
  type Placement='before'|'inside'|'after'|'root';
  function placement(e:DragEvent):Placement {
    const r=(e.currentTarget as HTMLElement).getBoundingClientRect(), fraction=(e.clientY-r.top)/r.height;
    return fraction<.25?'before':fraction>.75?'after':'inside';
  }
  function movePage(e:DragEvent,to?:Page){
    e.preventDefault();treeDrop='';
    const source=project.pages.find(p=>p.id===e.dataTransfer?.getData('studio/page'));
    reposition(source,to,to?placement(e):'root');
  }
  function reposition(source:Page|undefined,to:Page|undefined,where:Placement){
    if(!editing || busy || download || !source)return;
    const selection=new Set(selectedPages.includes(source.id)?selectedPages:[source.id]);
    const subtree=new Set<string>(),roots:Page[]=[];
    for(const {p} of treeRows(project.pages)){
      if(p.parentId && subtree.has(p.parentId))subtree.add(p.id);
      else if(selection.has(p.id)){roots.push(p);subtree.add(p.id);}
    }
    if(to && subtree.has(to.id))return;
    const parent=where==='inside'?to?.id:to?.parentId;
    const rootIds=new Set(roots.map(p=>p.id));
    const ordered=project.pages.filter(p=>!rootIds.has(p.id));
    const at=to && where!=='inside'?ordered.findIndex(p=>p.id===to.id)+(where==='after'?1:0):ordered.length;
    ordered.splice(at,0,...roots);
    if(roots.every(p=>p.parentId===parent) && ordered.every((p,i)=>p===project.pages[i]))return;
    commit();
    for(const p of roots)p.parentId=parent;
    project.pages=ordered;selectedPages=[...selection];pageAnchor=source.id;
    if(where==='inside' && parent && collapsedBranches.has(parent))toggleBranch(parent);
    change();
  }
  let pagePointer:{id:string;x:number;y:number;pointer:number}|undefined, suppressPageClick=false;
  function pageDown(e:PointerEvent,p:Page){
    if(isTauri() && editing && e.button===0){suppressPageClick=false;pagePointer={id:p.id,x:e.clientX,y:e.clientY,pointer:e.pointerId};}
  }
  function pagePointerMove(e:PointerEvent,finish=false){
    if(!pagePointer || pagePointer.pointer!==e.pointerId)return;
    const from=pagePointer;
    if(finish)pagePointer=undefined;
    if(!draggingPage && Math.hypot(from.x-e.clientX,from.y-e.clientY)<5)return;
    draggingPage=from.id;
    const hit=document.elementFromPoint(e.clientX,e.clientY);
    const row=hit?.closest<HTMLElement>('[data-page]'),to=project.pages.find(p=>p.id===row?.dataset.page);
    const rect=row?.getBoundingClientRect(),frac=rect?(e.clientY-rect.top)/rect.height:0;
    const where:Placement=frac<.25?'before':frac>.75?'after':'inside';
    treeDrop=to?to.id+' '+where:'';
    if(!finish)return;
    suppressPageClick=true;draggingPage='';treeDrop='';
    const src=project.pages.find(p=>p.id===from.id);
    if(to || hit?.closest('.root-drop'))reposition(src,to,to?where:'root');
    else if(src && hit?.closest('.viewport'))addPageLink(src,worldPoint(e));
  }
  let gesture: {box:Box; handle:string; px:number; py:number; startAngle:number; children:{o:Item;box:Box}[]} | undefined;
  function worldPoint(e:MouseEvent){
    const r=viewport.getBoundingClientRect();
    return {x:(e.clientX-r.left-tx)/zoom,y:(e.clientY-r.top-ty)/zoom};
  }
  function beginHandle(e:PointerEvent,handle:string){
    if(!editing || !box || e.button!==0)return;
    e.preventDefault();e.stopPropagation();inline='';
    const {x,y}=worldPoint(e),o=box;
    gesture={box:{...o},handle,px:x,py:y,startAngle:Math.atan2(y-o.y-o.h/2,x-o.x-o.w/2),
      children:(active && active.id===frameOnly?[active]:affected).map(v=>({o:v,box:{...v}}))};
    viewport.setPointerCapture(e.pointerId);
  }
  const fileFilters = [{name:'Tenkivo',extensions:['tkv']}];
  let release=$state<{current:string;version:string;notes:string;portable:boolean}|null>(null);
  let updateDialog:HTMLDialogElement, installing=$state(false), updateError=$state('');
  const updateInterval=60*60*1000;
  let checking=$state(false),cooldown=$state(false),updateTimer:ReturnType<typeof setTimeout>;
  let updateChecksActive=false;
  const updateLabel=$derived(release?'Update available · '+release.version:cooldown?'Up to date · Next check within one hour':checking?'Checking for updates…':'Check for updates');
  function scheduleUpdateCheck(){
    clearTimeout(updateTimer);
    if(!updateChecksActive)return;
    updateTimer=setTimeout(()=>{
      cooldown=false;
      void checkUpdates();
    },updateInterval);
  }
  async function checkUpdates(manual=false){
    if(!updateChecksActive || checking || cooldown)return;
    if(installing){scheduleUpdateCheck();return;}
    checking=true;
    recordActivity('Updates',manual?'Checking GitHub Releases on request.':'Checking GitHub Releases automatically.');
    try{
      const {notice:result,message}=await invoke<{notice:typeof release;message:string}>('check_update');
      recordActivity('Updates',message);
      if(!updateChecksActive || installing)return;
      const newVersion=result && result.version!==release?.version;
      release=result;
      if(newVersion){
        updateError='';
        if(!updateDialog.open)updateDialog.showModal();
      }else if(!result){
        if(updateDialog.open)updateDialog.close();
        if(!manual)return;
        status=message;cooldown=true;
      }
    }catch(error){if(manual)status='Update check failed: '+String(error);}
    finally{checking=false;scheduleUpdateCheck();}
  }
  function openUpdates(){
    if(release){
      if(!updateDialog.open)updateDialog.showModal();
    }else void checkUpdates(true);
  }
  async function applyUpdate(){
    if(!release || installing)return;
    const version=release.version;
    installing=true;
    try{
      if(dirty){
        await saveFile();
        if(dirty){installing=false;updateError='Save your project before restarting.';return;}
      }
      recordActivity('Updates','Downloading version '+version+'.');
      await invoke('install_update',{version});
      if(androidViewer){installing=false;updateDialog.close();return;}
      recordActivity('Updates','Version '+version+' is ready. Restarting Tenkivo.');
      await invoke('restart_after_update');
    }
    catch(err){installing=false;updateError=String(err);}
  }
  let range = $state<{id:string; start:number; end:number}>();
  let draftRange = $state<{start:number; end:number}>();
  let targetPage = $state(''), targetItem = $state('');
  let choices = $derived(project.pages.find(p=>p.id===targetPage)?.items ?? []);
  let beforeStart: number | undefined;
  function objectLink(o: Item): Destination | undefined {
    return o.link ?? (o.kind==='Page link' && o.target ? {pageId:o.target} : undefined);
  }
  let searchQuery=$state('');
  let searchType=$state<'all'|'pages'|'folders'|'objects'>('all');
  let searchTag=$state('');
  const activeSearchTag=$derived(catalog.find(tag=>tag.id===searchTag)?.id);
  let searchOpen=$state(false);
  let imagesOpen=$state(localStorage.getItem('ai-images-open')==='true');
  let imagesSide=$state(localStorage.getItem('ai-images-side')==='left'?'left':'right');
  $effect(()=>{localStorage.setItem('ai-images-open',String(imagesOpen));localStorage.setItem('ai-images-side',imagesSide);});
  let aiOpen=$state(localStorage.getItem('ai-open')==='true');
  let aiSide=$state(localStorage.getItem('ai-side')==='left'?'left':'right');
  $effect(()=>{localStorage.setItem('ai-open',String(aiOpen));localStorage.setItem('ai-side',aiSide);});
  let searchSide=$state(localStorage.getItem('search-side-v2')==='left'?'left':'right');
  $effect(()=>{
    localStorage.setItem('search-side-v2',searchSide);
  });
  let searchInput=$state<HTMLInputElement>();
  async function openSearch(){
    searchOpen=true;
    await tick();
    searchInput?.focus();
    searchInput?.select();
  }
  const searchResults=$derived.by(()=>{
    const query=searchQuery.trim().toLocaleLowerCase();
    const results:{label:string;detail:string;to:Destination;filtered:boolean;path:string}[]=[];
    if(!query && !activeSearchTag)return results;
    const paths=new Map<string,string>();
    for(const {p} of treeRows(project.pages)){
      const parent=p.parentId ? paths.get(p.parentId) : undefined;
      paths.set(p.id,parent ? parent+' / '+p.name : p.name);
    }
    for(const p of project.pages){
      const pagePath=paths.get(p.id)??p.name;
      const tags=pageTags.get(p.id)??[];
      const pageFiltered=!matchesTags(tags,filters);
      const pageType=p.folder?'folders':'pages';
      if((searchType==='all' || searchType===pageType) &&
         (!activeSearchTag || tags.includes(activeSearchTag)) && p.name.toLocaleLowerCase().includes(query))
        results.push({label:p.name,detail:p.folder?'Folder':'Page',to:{pageId:p.id},filtered:pageFiltered,path:pagePath});
      if(searchType!=='all' && searchType!=='objects')continue;
      for(const o of p.items){
        const objectTags=itemTags(o,p.id);
        if(activeSearchTag && !objectTags.includes(activeSearchTag))continue;
        const index=query && o.kind==='Note'?o.body.toLocaleLowerCase().indexOf(query):-1;
        const cell=query?o.tableRows?.flat().find(text=>text.toLocaleLowerCase().includes(query)):undefined;
        if(o.name.toLocaleLowerCase().includes(query) || index>=0 || cell){
          const excerpt=index>=0?' · '+o.body.slice(Math.max(0,index-24),index+query.length+40):cell?' · '+cell.slice(0,80):'';
          results.push({label:o.name,detail:p.name+' · '+o.kind+excerpt,to:{pageId:p.id,itemId:o.id},
            filtered:pageFiltered || !matchesTags(objectTags,filters),path:pagePath+' / '+o.name});
        }
      }
    }
    return results;
  });
  async function openSearchResult(to:Destination){
    const pages=new Map(project.pages.map(page=>[page.id,page]));
    const expanded=new Set(collapsedBranches);
    let changed=false;
    for(let parent=pages.get(to.pageId)?.parentId;parent;parent=pages.get(parent)?.parentId){
      changed=expanded.delete(parent) || changed;
    }
    if(changed){collapsedBranches=expanded;saveProjectView();}
    pagesOpen=true;
    await follow(to);
    if(current!==to.pageId)return;
    await tick();
    const entry=document.querySelector<HTMLElement>('.sidebar [data-page="'+CSS.escape(to.pageId)+'"]');
    entry?.scrollIntoView({block:'nearest'});
    if(!window.matchMedia('(prefers-reduced-motion: reduce)').matches){
      entry?.animate([{outline:'2px solid var(--accent)',outlineOffset:'-2px'},{outline:'2px solid transparent',outlineOffset:'-2px'}],{duration:1300});
    }
  }
  const incomingReferences=$derived.by(()=>{
    const sources:{label:string;to:Destination}[]=[];
    for(const p of project.pages)for(const o of p.items){
      const links=[objectLink(o),...(o.textLinks??[]).map(link=>link.to)];
      if(links.some(to=>to && !to.url && to.pageId===current && to.itemId===(folderIndex?undefined:active?.id))){
        sources.push({label:p.name+' / '+o.name,to:{pageId:p.id,itemId:o.id}});
      }
    }
    return sources;
  });
  function labelFor(to: Destination) {
    if(to.url)return to.url;
    const p=project.pages.find(p=>p.id===to.pageId);
    if(!p)return 'Missing page';
    return to.itemId ? p.name+' / '+(p.items.find(o=>o.id===to.itemId)?.name ?? 'Missing object') : p.name;
  }
  async function follow(to: Destination) {
    if(to.url){
      const url=webAddress(to.url);
      if(url)try{if(isTauri())await invoke('open_web',{url:url.href});else window.open(url.href,'_blank','noopener');}
      catch(error){status=String(error);}
      return;
    }
    const p=project.pages.find(p=>p.id===to.pageId);
    const target=p?.items.find(o=>o.id===to.itemId);
    if(!p || (to.itemId && !target)){status='Link destination is missing.';return;}
    await navigate(p);
    if(target){if(p.folder){folderCanvas=p.id;await tick();}if(!matchesTags(itemTags(target),filters)){status='Destination hidden by tag filters.';return;}ids=[target.id];fit([target]);}
  }
  function markdownLinks(node:HTMLElement){
    function click(event:MouseEvent){
      const link=(event.target as Element).closest('a');
      if(!link)return;
      event.preventDefault();
      const href=link.getAttribute('href')??'';
      if(href.startsWith('tenkivo:')){
        const [pageId,itemId]=href.slice(8).split('#').map(decodeURIComponent);
        void follow({pageId,itemId});
      }else if(webAddress(href))void follow({pageId:'',url:href});
    }
    node.addEventListener('click',click);
    return {destroy(){node.removeEventListener('click',click);}};
  }
  function remember(o:Item, field:HTMLTextAreaElement) {
    range={id:o.id,start:field.selectionStart,end:field.selectionEnd};
  }
  function updateText(o:Item, field:HTMLTextAreaElement) {
    editBody(o,field.value,Math.min(beforeStart ?? Infinity,field.selectionStart));
    if(!o.styles?.length && !o.textLinks?.length && looksLikeMarkdown(o.body))o.markdown=true;
    beforeStart=undefined;remember(o,field);change();
  }
  let webTarget=$state(''), linkType=$state('project');
  function chooseLink(span?: {start:number;end:number}) {
    if(!editing || (!active && !imageSelection.length))return;
    draftRange=span && {start:span.start,end:span.end};
    const existing=active?(span?active.textLinks?.find(l=>l.start===span.start && l.end===span.end)?.to:objectLink(active)):undefined;
    webTarget=existing?.url??'';linkType=webTarget?'web':'project';
    targetPage=existing?.pageId || current;targetItem=existing?.itemId ?? '';
    ask('Internal link');
  }
  function storeLink(to?:Destination) {
    if(!editing)return;
    if(!active){
      if(!imageSelection.length || (to?.pageId===current && imageSelection.some(image=>image.id===to.itemId)))return;
      updateSelection(imageSelection,item=>{item.link=to;});
      dialog.close();return;
    }
    if(draftRange){
      const {start,end}=draftRange;
      if(active.markdown && to){
        const href=to.url??'tenkivo:'+encodeURIComponent(to.pageId)+(to.itemId?'#'+encodeURIComponent(to.itemId):'');
        active.body=active.body.slice(0,start)+'['+active.body.slice(start,end)+']('+href+')'+active.body.slice(end);
        change();dialog.close();range=undefined;return;
      }
      const kept:TextLink[]=[];
      for(const old of active.textLinks ?? []){
        if(old.end<=start || old.start>=end){kept.push(old);continue;}
        if(old.start<start)kept.push({...old,end:start});
        if(old.end>end)kept.push({...old,start:end});
      }
      if(to)kept.push({start,end,to});
      active.textLinks=kept.sort((a,b)=>a.start-b.start);
    }else{active.link=to;if(active.kind==='Page link')active.target=undefined;}
    change();dialog.close();range=undefined;
  }
  type Revision={doc:typeof initial;page:string};
  let revisions:Revision[]=[{doc:structuredClone(initial),page:initial.pages[0].id}];
  let revision=$state(0), revisionCount=$state(1);
  let savedRevision:Revision|undefined=revisions[0], pending=false;
  let typingField:HTMLElement|null=null,lastTyped=0;
  let historyPageId=$state(''), chosenVersionId=$state('');
  let historyPage=$derived(project.pages.find(p=>p.id===historyPageId));
  let pageVersions=$derived((project.pageHistory??[]).filter(v=>v.page.id===historyPageId).slice().reverse());
  let chosenVersion=$derived(pageVersions.find(v=>v.id===chosenVersionId));
  let changedBy=new Map<string,ProjectUser>();
  function pageSnapshot(p:Page,previous?:Page){
    const {parentId:_,...content}=p;
    return shareSnapshot(content,previous);
  }
  function versionFor(p:Page, date:string|null, author?:ProjectUser, restoredFrom?:string):PageVersion{
    return {id:crypto.randomUUID(),date,author:author?{...author}:undefined,restoredFrom,page:pageSnapshot(p)};
  }
  function samePageContent(page:Page,previous:Page){
    const old=pageSnapshot(previous);
    return pageSnapshot(page,old)===old;
  }
  function checkpointPages(only?:Page){
    const versions=[...project.pageHistory??[]];
    const latestByPage=new Map(versions.map(v=>[v.page.id,v]));
    for(const page of only?[only]:[...project.pages,...project.trash??[]]){
      const latest=latestByPage.get(page.id);
      const snapshot=pageSnapshot(page,latest?.page);
      if(snapshot!==latest?.page){
        const author=changedBy.get(page.id)??editor;
        versions.push({id:crypto.randomUUID(),date:new Date().toISOString(),author:author?{...author}:undefined,page:snapshot});
      }
    }
    return versions;
  }
  type CleanupFile={name:string;bytes:number|null;blob?:string};
  type CleanupPreview={files:CleanupFile[];revision:string;warnings:string[]};
  let cleanupPage=$state(''),cleanupKeep=$state(10),cleanupIds=$state<string[]>([]);
  let cleanupPreview=$state<CleanupPreview>(),cleanupError=$state(''),cleanupWorking=$state(false);
  async function previewCleanup(){
    cleanupPreview=undefined;cleanupError='';cleanupWorking=true;
    try{
      const history=project.pageHistory??[], counts=new Map<string,number>();
      const removed=new Set<string>();
      for(const v of [...history].reverse()){
        if(cleanupPage && v.page.id!==cleanupPage)continue;
        const n=counts.get(v.page.id)??0;
        if(n>=cleanupKeep)removed.add(v.id);
        counts.set(v.page.id,n+1);
      }
      cleanupIds=[...removed];
      if(!removed.size){cleanupPreview={files:[],revision:'',warnings:[]};return;}
      if(!onlineProject){
        cleanupPreview=await invoke<CleanupPreview>('cleanup_local_history',{path,ids:cleanupIds,expected:null});
        return;
      }
      function assets(pages:Page[]){
        const result=new Map<string,CleanupFile>();
        for(const page of pages)for(const o of page.items){
          if(o.attachment?.shared)result.set(o.attachment.shared.sha256,{name:o.name,bytes:null,blob:o.attachment.shared.blob});
          if(o.kind==='Image' && o.source?.startsWith('data:image/')){
            const src=o.source;
            result.set(src,{name:o.name,bytes:Math.floor((src.length-src.indexOf(',')-1)*3/4)-(src.endsWith('==')?2:src.endsWith('=')?1:0)});
          }
        }
        return result;
      }
      const kept=assets([...project.pages,...project.trash??[],...history.filter(v=>!removed.has(v.id)).map(v=>v.page)]);
      const files=[...assets(history.filter(v=>removed.has(v.id)).map(v=>v.page))].filter(([key])=>!kept.has(key)).map(([,file])=>file);
      const blobs=[...new Set(files.flatMap(f=>f.blob?[f.blob]:[]))];
      if(blobs.length){
        try{
          const sizes=await invoke<Record<string,number>>('history_file_sizes',{repo:onlineProject.repo,blobs});
          for(const file of files)if(file.blob)file.bytes=sizes[file.blob]??null;
        }catch(e){recordError('Read history file sizes',e);}
      }
      cleanupPreview={files,revision:onlineProject.sha,warnings:[]};
    }catch(e){cleanupError=String(e);recordError('Preview history cleanup',e);}
    finally{cleanupWorking=false;}
  }
  async function openCleanup(pageId=''){
    if(!editing || busy)return;
    cleanupPage=pageId;cleanupKeep=10;cleanupPreview=undefined;cleanupIds=[];cleanupError='';
    dialogType='Clean up history';
    if(!dirty && (onlineProject || path))await previewCleanup();
  }
  async function confirmCleanup(){
    if(!editing || busy || dirty || cleanupWorking || !cleanupPreview || !cleanupIds.length)return;
    busy=true;cleanupWorking=true;
    try{
      const removed=new Set(cleanupIds);
      const kept=(project.pageHistory??[]).filter(v=>!removed.has(v.id));
      let warnings:string[]=[];
      if(onlineProject){
        const remote=onlineProject;
        const result=await invoke<{sha:string;branch:string}>('online_save',{repo:remote.repo,branch:remote.branch,sha:cleanupPreview.revision,document:JSON.stringify(await compactSaveDocument(shareSnapshot({...project,pageHistory:kept}),'',remote.repo))});
        onlineProject={...remote,...result};
      }else{
        const result=await invoke<CleanupPreview>('cleanup_local_history',{path,ids:cleanupIds,expected:cleanupPreview.revision});
        warnings=result.warnings;
      }
      project.pageHistory=kept;resetEdits(true);chosenVersionId='';
      status='History cleaned';cleanupPreview=undefined;cleanupIds=[];
      if(warnings.length){cleanupError='History cleaned. Some files could not be removed: '+warnings.join(', ');recordError('History cleanup',cleanupError);}
      else dialogType=cleanupPage?'Page history':'Project settings';
    }catch(e){cleanupError=String(e);recordError('History cleanup',e);}
    finally{busy=false;cleanupWorking=false;}
  }
  function showPageHistory(p:Page){
    historyPageId=p.id;chosenVersionId='';ask('Page history');menu=undefined;
  }
  function restorePageVersion(){
    const p=historyPage, source=chosenVersion;
    if(!p || !source || !editor || !editing || busy)return;
    commit();
    const versions=checkpointPages(p);
    const saved=shareSnapshot(source.page);
    p.name=saved.name;p.items=saved.items;p.departments=saved.departments;p.connections=saved.connections;p.coverImage=saved.coverImage;
    versions.push(versionFor(p,new Date().toISOString(),editor,source.id));
    project.pageHistory=versions;
    change();
    chosenVersionId='';
    status='Page restored. Save to keep this version.';
  }
  function resetEdits(saved:boolean){
    changedBy.clear();
    if(androidViewer || download){revisions=[];revisionCount=0;revision=0;savedRevision=undefined;pending=false;typingField=null;dirty=false;return;}
    if(saved && !project.pageHistory){
      project.pageHistory=[...project.pages,...project.trash??[]].map(p=>versionFor(p,null));
    }
    revisions=[{doc:shareSnapshot(project),page:current}];revision=0;revisionCount=1;
    savedRevision=saved?revisions[0]:undefined;pending=false;typingField=null;dirty=!saved;
  }
  function commit(){
    if(!pending)return;
    queueRecovery();
    pending=false;
    const field=document.activeElement;
    const textField=field instanceof HTMLTextAreaElement || (field instanceof HTMLInputElement && field.type==='text')?field:null;
    const merge=textField && textField===typingField && performance.now()-lastTyped<750 &&
      revision>0 && revision===revisions.length-1 && revisions[revision]!==savedRevision;
    const previous=revisions[revision].doc;
    const transformed=transformPage===current && previous.pages.find(p=>p.id===current);
    const {pageHistory:_,...editable}=project;
    const next=transformed?undefined:shareSnapshot(editable,previous);
    if(editor && transformed){
      changedBy.set(current,{...editor});
      if(onlineProject && editing)modifiedPage=current;
    }else if(editor){
      const oldPages=new Map([...previous.pages,...previous.trash??[]].map(p=>[p.id,p]));
      for(const p of [...next!.pages,...next!.trash??[]]){
        const old=oldPages.get(p.id);
        if(!old || (p!==old && !samePageContent(p,old))){
          changedBy.set(p.id,{...editor});
          if(onlineProject && editing && p.id===current)modifiedPage=current;
        }
      }
    }
    const patches:Geometry[]=[];
    const transformedPage=transformed && {...transformed,items:transformed.items.map((old,i)=>{
      const o=board.items[i];
      if(o.x===old.x && o.y===old.y && o.w===old.w && o.h===old.h && o.rotation===old.rotation && o.parent===old.parent)return old;
      const geometry={id:o.id,x:o.x,y:o.y,w:o.w,h:o.h,rotation:o.rotation,parent:o.parent};
      patches.push(geometry);return {...old,...geometry};
    })};
    if(transformed)pendingGeometry.push({pageId:current,items:patches});else fullRecovery=true;
    const entry={doc:transformedPage?{...previous,pageHistory:undefined,pages:previous.pages.map(p=>
      p===transformed?transformedPage:p)}:next!,page:current};
    if(merge)revisions[revision]=entry;
    else{revisions.splice(revision+1);revisions.push(entry);if(revisions.length>101)revisions.shift();revision=revisions.length-1;}
    revisionCount=revisions.length;typingField=textField;lastTyped=performance.now();
  }
  let exportedPdf=$state('');
  function exportNotice(message:string,destination=''){
    exportedPdf=destination;status=message;
  }
  async function openExport(folder:boolean){
    try{await invoke('open_pdf_location',{destination:exportedPdf,folder});}
    catch(error){status=String(error);}
  }
  let recoverySession:string=crypto.randomUUID();
  let recoveryTimer:ReturnType<typeof setTimeout>|undefined;
  let recoveryDialog:HTMLDialogElement;
  let recoverable=$state.raw<DraftHeader[]>([]);
  let discardDrafts=$state.raw<DraftHeader[]>([]);
  let recoveryAction=$state(false),recoveryError=$state('');
  let fullRecovery=true, pendingGeometry:Changes=[],baseSession='';
  let recoveryWorker:Worker|undefined,jobId=0,recoveryWriting=false;
  const jobs=new Map<number,{resolve:()=>void;reject:(error:Error)=>void}>();
  function recoveryJob(data:Record<string,unknown>){
    if(!recoveryWorker){
      recoveryWorker=new Worker(new URL('./recovery.worker.ts',import.meta.url),{type:'module'});
      recoveryWorker.onmessage=({data})=>{
        const job=jobs.get(data.id);jobs.delete(data.id);
        if(data.error){fullRecovery=true;job?.reject(Error(data.error));}else job?.resolve();
      };
      recoveryWorker.onerror=e=>{
        fullRecovery=true;recoveryWorker?.terminate();recoveryWorker=undefined;
        for(const job of jobs.values())job.reject(Error(e.message));jobs.clear();
      };
    }
    const id=++jobId;
    return new Promise<void>((resolve,reject)=>{
      jobs.set(id,{resolve,reject});
      try{recoveryWorker!.postMessage({...data,id});}catch(error){jobs.delete(id);fullRecovery=true;reject(error);}
    });
  }
  function removeDraft(key:string,session:string){
    fullRecovery=true;
    draftImages.clear();
    return recoveryJob({remove:true,key,session});
  }
  function reportRecoveryError(error:unknown){
    recordError('Local recovery',error);
    status='Local recovery failed. Save your project manually.';
  }
  function queueRecovery(){
    if(androidViewer || welcome || download || recoveryTimer!==undefined)return;
    const generation=projectGeneration;
    recoveryTimer=setTimeout(()=>{
      recoveryTimer=undefined;
      if(generation!==projectGeneration || !dirty || welcome || download)return;
      if(drag || gesture || recoveryWriting){queueRecovery();return;}
      try{
        const draft={projectKey:projectViewKey(true),session:recoverySession,updated:Date.now(),
          page:current,sha:onlineProject?.sha};
        const full=fullRecovery || baseSession!==recoverySession;
        if(full)sampleMemory(4);
        const document=full?packDraft({...revisions[revision].doc,pageHistory:shareSnapshot(project.pageHistory)},draftImages):undefined;
        const changes=pendingGeometry;
        pendingGeometry=[];fullRecovery=false;baseSession=recoverySession;
        recoveryWriting=true;
        void recoveryJob({header:draft,document,changes}).catch(reportRecoveryError).finally(()=>{recoveryWriting=false;});
      }catch(error){reportRecoveryError(error);}
    },750);
  }
  async function checkRecovery(manual=false){
    if(androidViewer)return;
    const generation=projectGeneration,key=projectViewKey(true);
    try{
      const drafts=await draftsFor(key);
      if(generation!==projectGeneration || welcome)return;
      recoverable=drafts.filter(draft=>draft.session!==recoverySession);
      if((manual || recoverable.length) && !recoveryDialog.open){
        discardDrafts=[];recoveryError='';recoveryDialog.showModal();
      }
    }catch(error){reportRecoveryError(error);}
  }
  async function discardRecoveryDrafts(){
    if(recoveryAction || !discardDrafts.length)return;
    const generation=projectGeneration,key=projectViewKey(true);
    const sessions=new Set(discardDrafts
      .filter(draft=>draft.projectKey===key && draft.session!==recoverySession)
      .map(draft=>draft.session));
    if(!sessions.size)return;
    recoveryAction=true;
    recoveryError='';
    try{
      await removeDrafts(key,[...sessions]);
      if(generation!==projectGeneration)return;
      recoverable=recoverable.filter(draft=>!sessions.has(draft.session));
      discardDrafts=[];
      if(!recoverable.length)recoveryDialog.close();
    }catch(error){
      recordError('Discard recovery drafts',error);
      recoveryError='Could not discard the drafts. Please try again.';
    }finally{recoveryAction=false;}
  }
  async function recover(draft:DraftHeader){
    if(recoveryAction || dirty || !canSaveProject || draft.projectKey!==projectViewKey(true))return;
    recoveryAction=true;recoveryError='';
    try{
      const generation=projectGeneration;
      const recovered=await readDraft(draft);
      if(generation!==projectGeneration || dirty || !canSaveProject)return;
      if(!validProject(recovered))throw Error('Invalid recovery draft.');
      if(onlineProject)checkOnlineAttachments(recovered);
      project=recovered;
      if(onlineProject && draft.sha)onlineProject={...onlineProject,sha:draft.sha};
      resetViews();recoverySession=draft.session;
      await navigate(project.pages.find(p=>p.id===draft.page)??project.pages[0]);
      resetEdits(false);recoveryDialog.close();status='Draft restored. Review your changes before saving.';
    }catch(error){
      reportRecoveryError(error);
      recoveryError='Could not restore the draft.';
    }finally{recoveryAction=false;}
  }
  let transformPage='';
  function transformChanged(){
    if(!pending)transformPage=current;
    dirty=true;status='';pending=true;
  }
  function change(){
    transformPage='';
    dirty=true;status='';pending=true;
    if(!gesture && !drag)queueMicrotask(()=>{if(!gesture && !drag)commit();});
  }
  function restoreEdit(direction:number){
    if(!editing || busy || copying)return;
    commit();const next=revision+direction,entry=revisions[next];if(!entry)return;
    typingField=null;gesture=undefined;liveBox=undefined;drag=undefined;marquee=undefined;
    range=undefined;menu=undefined;inline='';frameOnly='';playing='';
    const oldPage=current,affectedPage=direction<0?revisions[revision].page:entry.page;
    const pageHistory=project.pageHistory;
    const {pageHistory:_,...editable}=entry.doc;
    project={...shareSnapshot(editable),pageHistory};revision=next;
    if(editorId!==onlineIdentity?.id && !project.users?.some(u=>u.id===editorId)){stopDrawing();editing=false;editorId='';}
    current=project.pages.find(p=>p.id===affectedPage)?.id??project.pages.find(p=>p.id===entry.page)?.id??project.pages[0].id;
    selectedPages=[current];pageAnchor=current;
    ids=ids.filter(id=>board.items.some(o=>o.id===id));
    filters=filters.filter(d=>departments.includes(d));
    history=history.filter(v=>project.pages.some(p=>p.id===v.page));cursor=history.map(v=>v.page).lastIndexOf(current);
    if(cursor<0){history.push(view());cursor=history.length-1;}trimHistory();
    if(current!==oldPage)fit();
    fullRecovery=true;
    dirty=entry!==savedRevision || shareSnapshot(pageHistory,savedRevision?.doc.pageHistory)!==savedRevision?.doc.pageHistory;status=direction<0?'Undone':'Redone';if(dirty)queueRecovery();else void removeDraft(projectViewKey(true),recoverySession).catch(reportRecoveryError);
  }
  const readHint='Read mode is on. Press E to enable editing.';
  function toggleEdit() { openingEditPending=false;stopDrawing();wire=undefined;selectedConnection='';if(!editing){requestEditing();return;} frameOnly='';editing=false;editorId=''; if(status===readHint)status='';inline='';gesture=undefined;liveBox=undefined;drag=undefined; }
  function fit(objects: Item[] = picked.length ? picked : board.items.filter(o=>matchesTags(itemTags(o),filters))) {
    if (!objects.length) {zoom=1;tx=30;ty=40;return;}
    const boxes=objects.map(bounds);
    const left=Math.min(...boxes.map(o=>o.x)), top=Math.min(...boxes.map(o=>o.y));
    const w=Math.max(...boxes.map(o=>o.x+o.w))-left, h=Math.max(...boxes.map(o=>o.y+o.h))-top;
    zoom=Math.max(.05,Math.min(1.35,(width-70)/w,(height-70)/h));
    tx=(width-w*zoom)/2-left*zoom; ty=(height-h*zoom)/2-top*zoom;
  }
  async function navigate(p: Page) { sampleMemory(5); selectedPages=[p.id];pageAnchor=p.id;stopDrawing();wire=undefined;selectedConnection=''; typingField=null;frameOnly='';playing='';
    rememberView();folderCanvas='';current=p.id;saveProjectView(); ids=[]; inline=''; range=undefined; drag=undefined;gesture=undefined;liveBox=undefined;marquee=undefined;menu=undefined;await tick();fit();
    history=history.slice(0,cursor+1);history.push(view());cursor=history.length-1;trimHistory();
  }
  function scale(factor:number, x=width/2,y=height/2) {
    const next=Math.max(.05,Math.min(5,zoom*factor));
    tx=x-(x-tx)*next/zoom; ty=y-(y-ty)*next/zoom; zoom=next;
  }
  function wheel(e: WheelEvent) {
    e.preventDefault(); const r=viewport.getBoundingClientRect();
    scale(Math.exp(-Math.max(-200,Math.min(200,e.deltaY))*.002),e.clientX-r.left,e.clientY-r.top);
  }
  let altHeld=$state(false),selectedConnection=$state('');
  let wire=$state<{pointer:number;from:ObjectPort;x:number;y:number;target?:ObjectPort}>();
  const connectable=$derived(board.items.filter(o=>matchesTags(itemTags(o),filters)));
  const connectionObjects=$derived(new Map(connectable.map(o=>[o.id,o])));
  const arrows=$derived((board.connections??[]).flatMap(edge=>{
    const from=connectionObjects.get(edge.from.objectId),to=connectionObjects.get(edge.to.objectId);
    return from && to?[{id:edge.id,path:connectionPath(portPosition(from,edge.from.side),portPosition(to,edge.to.side))}]:[];
  }));
  const previewArrow=$derived.by(()=>{
    if(!wire)return;
    const from=connectionObjects.get(wire.from.objectId);
    if(!from)return;
    const target=wire.target && connectionObjects.get(wire.target.objectId);
    return connectionPath(portPosition(from,wire.from.side),target && wire.target
      ?portPosition(target,wire.target.side):{x:wire.x,y:wire.y,dx:0,dy:0});
  });
  function beginConnection(e:PointerEvent,from:ObjectPort){
    if(e.button!==0 || !editing)return;
    e.stopPropagation();e.preventDefault();
    const {x,y}=worldPoint(e);
    wire={pointer:e.pointerId,from,x,y};viewport.setPointerCapture(e.pointerId);
  }
  function updateConnection(e:PointerEvent){
    if(!wire || wire.pointer!==e.pointerId)return;
    const p=worldPoint(e);
    wire.x=p.x;wire.y=p.y;
    const hit=document.elementFromPoint(e.clientX,e.clientY)?.closest<HTMLElement>('[data-port-side]');
    const objectId=hit?.dataset.portObject,side=hit?.dataset.portSide as ObjectPort['side']|undefined;
    wire.target=objectId && side && objectId!==wire.from.objectId?{objectId,side}:undefined;
  }
  function finishConnection(e:PointerEvent){
    if(!wire || wire.pointer!==e.pointerId)return;
    updateConnection(e);
    const {from,target}=wire;wire=undefined;
    if(!target || !editing || !connectionObjects.has(from.objectId) || !connectionObjects.has(target.objectId))return;
    const same=(a:ObjectPort,b:ObjectPort)=>a.objectId===b.objectId && a.side===b.side;
    const existing=board.connections?.find(c=>same(c.from,from) && same(c.to,target));
    const id=existing?.id??crypto.randomUUID();
    if(!existing){board.connections=[...board.connections??[],{id,from,to:target}];change();}
    selectConnection(id);
  }
  function selectConnection(id:string){selectedConnection=id;ids=[];focusArea='canvas';menu=undefined;}
  function deleteConnection(){
    if(!editing || !selectedConnection)return;
    board.connections=board.connections?.filter(c=>c.id!==selectedConnection);selectedConnection='';change();
  }
  let drawingMode=$state(false),brushColor=$state('#4b8ee8'),brushSize=$state(5);
  let stroke=$state<(BrushStroke & {pointer:number})>();
  let draftStrokes=$state<BrushStroke[]>([]);
  function stopDrawing(){drawingMode=false;stroke=undefined;draftStrokes=[];}
  function acceptDrawing(){
    if(!drawingMode || !editing)return;
    const strokes=$state.snapshot(draftStrokes);
    if(stroke){
      const {points,color,thickness}=$state.snapshot(stroke);
      strokes.push({points,color,thickness});
    }
    if(strokes.length){
      let left=Infinity,right=-Infinity,top=Infinity,bottom=-Infinity;
      for(const {points,thickness} of strokes){
        const padding=thickness/2+2;
        for(const p of points){
          left=Math.min(left,p.x-padding);right=Math.max(right,p.x+padding);
          top=Math.min(top,p.y-padding);bottom=Math.max(bottom,p.y+padding);
        }
      }
      const w=right-left,h=bottom-top;
      const object=add('Drawing',{x:left,y:top,w,h,drawing:{width:w,height:h,strokes:strokes.map(s=>({
        ...s,points:s.points.map(p=>({x:p.x-left,y:p.y-top}))
      }))}});
      if(object)object.parent=board.items.find(f=>f.kind==='Frame' && contains(f,object))?.id;
    }
    stopDrawing();
  }
  function extendStroke(e:PointerEvent){
    if(!stroke || stroke.pointer!==e.pointerId)return;
    const p=worldPoint(e);
    const last=stroke.points[stroke.points.length-1];
    if(Math.hypot(last.x-p.x,last.y-p.y)>=.5/zoom)stroke.points.push(p);
  }
  function finishStroke(e:PointerEvent){
    if(!stroke || stroke.pointer!==e.pointerId)return;
    extendStroke(e);
    const {points,color,thickness}=$state.snapshot(stroke);
    draftStrokes.push({points,color,thickness});
    stroke=undefined;
  }
  const viewerPointers=new Map<number,{x:number;y:number}>();
  let viewerTap:Element|null=null;
  let viewerOrigin={x:0,y:0};
  function viewerDown(event:PointerEvent){
    const target=event.target;
    if(event.button!==0 || !(target instanceof Element) || target.closest('a,button,input,textarea,select,audio,video,iframe'))return;
    if(!viewerPointers.size){
      viewerOrigin={x:event.clientX,y:event.clientY};
      viewerTap=target.closest('[data-id]');
    }else viewerTap=null;
    viewerPointers.set(event.pointerId,{x:event.clientX,y:event.clientY});
    viewport.setPointerCapture(event.pointerId);
  }
  function viewerMove(event:PointerEvent){
    const previous=viewerPointers.get(event.pointerId);
    if(!previous)return;
    const other=[...viewerPointers].find(([id])=>id!==event.pointerId)?.[1];
    const x=event.clientX,y=event.clientY;
    if(Math.hypot(x-viewerOrigin.x,y-viewerOrigin.y)>7)viewerTap=null;
    if(other){
      const distance=Math.hypot(previous.x-other.x,previous.y-other.y);
      if(distance>0){
        const bounds=viewport.getBoundingClientRect();
        scale(Math.hypot(x-other.x,y-other.y)/distance,(previous.x+other.x)/2-bounds.left,(previous.y+other.y)/2-bounds.top);
      }
    }
    const factor=other?.x===undefined ? 1 : .5;
    tx+=(x-previous.x)*factor;ty+=(y-previous.y)*factor;
    viewerPointers.set(event.pointerId,{x,y});
  }
  function viewerEnd(event:PointerEvent){
    if(!viewerPointers.delete(event.pointerId))return;
    const tap=viewerTap;viewerTap=null;
    if(event.type!=='pointerup' || viewerPointers.size || !tap)return;
    const object=board.items.find(item=>item.id===tap.getAttribute('data-id'));
    if(!object)return;
    if(!object.markdown && (object.attachment || object.url))void openResource(object);
    else{const link=objectLink(object);if(link)void follow(link);}
  }
  type Guide={axis:'x'|'y';position:number;start:number;end:number};
  let guides=$state<Guide[]>([]);
  let targets:Box[]=[], movingBox:Box|undefined, lastMove:PointerEvent|undefined;
  function moveObjects(event:PointerEvent,snappingActive:boolean){
    if(!drag || !movingBox)return;
    const source=movingBox,anchor=drag.objects[0];
    const offset={x:(event.clientX-drag.x)/zoom,y:(event.clientY-drag.y)/zoom};
    const lines:Guide[]=[];
    for(const axis of ['x','y'] as const){
      const size=axis==='x'?'w':'h',cross=axis==='x'?'y':'x',crossSize=axis==='x'?'h':'w';
      let nearest=6/zoom, correction=0, guide:Guide|undefined;
      if(snappingActive)for(const target of targets){
        for(const a of [0,.5,1])for(const b of [0,.5,1]){
          const position=target[axis]+target[size]*b;
          const delta=position-(source[axis]+offset[axis]+source[size]*a);
          if(Math.abs(delta)>=nearest)continue;
          nearest=Math.abs(delta);correction=delta;
          guide={axis,position,start:target[cross],end:target[cross]+target[crossSize]};
        }
      }
      if(guide){offset[axis]+=correction;lines.push(guide);}
      else if(snappingActive)offset[axis]=snap(anchor[axis]+offset[axis],snapping.move)-anchor[axis];
    }
    for(const line of lines){
      const cross=line.axis==='x'?'y':'x',size=line.axis==='x'?'h':'w';
      line.start=Math.min(line.start,source[cross]+offset[cross]);
      line.end=Math.max(line.end,source[cross]+offset[cross]+source[size]);
    }
    guides=lines;
    for(const v of drag.objects){v.o.x=v.x+offset.x;v.o.y=v.y+offset.y;}
    transformChanged();
  }
  function down(e:PointerEvent) {
    if(e.button>1 || (e.button===0 && (e.target as HTMLElement).closest('a,input,textarea,[contenteditable],button,audio,video,.drawing-toolbar')))return;
    if(e.button===0 && cropping){cropEdit=undefined;return;}
    focusArea='canvas';menu=undefined;selectedConnection='';
    if(drawingMode && editing && e.button===0){
      if(stroke || drag)return;
      e.preventDefault();
      stroke={pointer:e.pointerId,points:[worldPoint(e)],color:brushColor,thickness:brushSize/zoom};
      viewport.setPointerCapture(e.pointerId);
      return;
    }
    if(stroke)return;
    const hit=(e.target as HTMLElement).closest<HTMLElement>('[data-id]');
    const o=board.items.find(v=>v.id===hit?.dataset.id);
    if(titleId)(document.activeElement as HTMLElement)?.blur();const pan=e.button===1;if(!pan && (o?.id!==frameOnly || e.shiftKey))frameOnly='';
    if(!pan){
      inline='';range=undefined;
      if(!o){const p=worldPoint(e);marquee={...p,endX:p.x,endY:p.y,prior:e.shiftKey?[...ids]:[]};ids=marquee.prior;viewport.setPointerCapture(e.pointerId);return;}
      if(e.shiftKey){ids=ids.includes(o.id)?ids.filter(id=>id!==o.id):[...ids,o.id];return;}
      if(!ids.includes(o.id))ids=[o.id];
      if(!editing)return;
    }
    e.preventDefault();drag={x:e.clientX,y:e.clientY,tx,ty,objects:pan?[]:(active && active.id===frameOnly?[active]:affected).map(o=>({o,x:o.x,y:o.y})),pan};
    lastMove=undefined;guides=[];movingBox=undefined;
    if(drag.objects.length){
      const moving=new Set(drag.objects.map(v=>v.o.id));
      movingBox=enclosure(selectedRoots.map(bounds));
      targets=visible.filter(object=>!moving.has(object.id)).map(bounds);
    }
    (hit?(e.target as Element):viewport).setPointerCapture(e.pointerId);
  }
  function move(e:PointerEvent) {
    if(wire){updateConnection(e);return;}
    if(stroke){extendStroke(e);return;}
    if(marquee){
      const p=worldPoint(e),m=marquee;m.endX=p.x;m.endY=p.y;
      const l=Math.min(m.x,p.x),r=Math.max(m.x,p.x),t=Math.min(m.y,p.y),b=Math.max(m.y,p.y);
      const selected=board.items.filter(o=>{
        const x=o.x+o.w/2,y=o.y+o.h/2;
        return x>=l && x<=r && y>=t && y<=b && matchesTags(itemTags(o),filters);
      });
      ids=[...new Set([...m.prior,...selected.map(o=>o.id)])];return;
    }
    if(gesture && editing){
      const {box,px,py,handle,startAngle,children}=gesture;
      const {x,y}=worldPoint(e);
      const next=handle==='rotate'?{...box,rotation:(box.rotation??0)+(Math.atan2(y-box.y-box.h/2,x-box.x-box.w/2)-startAngle)*180/Math.PI}:resize(box,handle,x-px,y-py,e.ctrlKey?snapping.resize:0,e.shiftKey);
      if(handle==='rotate' && e.ctrlKey)next.rotation=snap(next.rotation??0,snapping.rotate)%360;
      liveBox=next;
      for(const child of children)Object.assign(child.o,mapChild(child.box,box,next));
      transformChanged();return;
    }
    if(!drag) return;
    const dx=e.clientX-drag.x,dy=e.clientY-drag.y;
    if(drag.pan){tx=drag.tx+dx;ty=drag.ty+dy;}
    else if(dx || dy || lastMove){lastMove=e;moveObjects(e,e.ctrlKey);}
  }
  function up(e:PointerEvent) {
    if(wire){finishConnection(e);return;}
    if(stroke){finishStroke(e);return;}
    marquee=undefined;gesture=undefined;liveBox=undefined;
    if(drag && !drag.pan && Math.hypot(e.clientX-drag.x,e.clientY-drag.y)>3){
      for(const o of picked){
        if(o.kind!=='Frame' && (!o.parent || !ids.includes(o.parent)))
          o.parent=board.items.find(f=>f.kind==='Frame' && contains(f,o))?.id;
      }
    }
    guides=[];lastMove=undefined;drag=undefined;commit();
  }
  let titleId=$state(''), titleDraft=$state('');
  let cropEdit=$state<{item:Item;area:ImageCrop}>();
  let cropping=$derived(cropEdit && editing && !drawingMode && active===cropEdit.item && visible.includes(cropEdit.item) ? cropEdit : undefined);
  $effect(()=>{if(cropEdit && !cropping)cropEdit=undefined;});

  function finishCrop(apply:boolean){
    const edit=cropping;
    cropEdit=undefined;
    if(!apply || !edit)return;
    const {x,y,width,height}=edit.area;
    const next=x===0 && y===0 && width===1 && height===1?undefined:{x,y,width,height};
    if(JSON.stringify(next)===JSON.stringify(edit.item.imageCrop))return;
    edit.item.imageCrop=next;
    change();
  }
  function finishTitle(o:Item,apply:boolean){
    if(titleId!==o.id)return;
    titleId='';
    if(apply && titleDraft.trim() && titleDraft.trim()!==o.name){o.name=titleDraft.trim();change();}
  }
  async function activate(o:Item,event:MouseEvent) {
    const target=event.target as Element;
    if(target.closest('input,textarea,[contenteditable],audio,video,button'))return;
    if(editing && target.closest('.caption')){
      ids=[o.id];inline='';titleDraft=o.name;titleId=o.id;await tick();
      const field=viewport.querySelector<HTMLInputElement>('.object-title-input');field?.focus();field?.select();return;
    }
    if(editing && o.kind==='Frame'){ids=[o.id];frameOnly=frameOnly===o.id?'':o.id;return;}
    if(editing && o.kind==='Image'){
      if(!target.closest('.image-content img') || !(target as HTMLImageElement).naturalWidth)return;
      ids=[o.id];frameOnly='';inline='';focusArea='canvas';
      cropEdit={item:o,area:o.imageCrop?{...o.imageCrop}:{x:0,y:0,width:1,height:1}};
      return;
    }
    if(o.kind==='Note' && editing && (o.markdown || o.attachment)){
      const page=board;
      const source=localTextSource(o);
      if(source && !source.shared && o.markdownBaseline===o.body){
        try{
          const body=await invoke<string>('read_markdown',{project:path,attachment:source});
          if(board!==page || !editing || localTextSource(o)?.path!==source.path || o.markdownBaseline!==o.body)return;
          if(o.body!==body){editBody(o,body);o.markdownBaseline=body;change();}
        }catch(error){status=String(error);}
      }
      inline=o.id;await tick();viewport.querySelector<HTMLElement>(o.markdown?'.markdown-editor':'[contenteditable]')?.focus();return;
    }
    if(!o.markdown && (o.attachment || o.url)){await openResource(o);return;}
    const to=objectLink(o);
    if(to && (!editing || o.kind==='Page link'))await follow(to);
    else if(!editing)status=readHint;
    else if(editing && o.kind==='Note'){inline=o.id;await tick();viewport.querySelector<HTMLElement>('[contenteditable]')?.focus();}
  }
  function frameColorFor(frame:Item){
    return frame.frameBackground??'#808080';
  }
  function add(kind:Kind, extra:Partial<Item>={}) {
    if(!editing)return;
    const o=item(kind,kind==='Note'?'New note':kind,(width/2-tx)/zoom-110,(height/2-ty)/zoom-60,{inheritDepartment:true,...extra});
    if(kind==='Note' && o.markdown){
      const card=document.createElement('div');
      card.className='object markdown-measure';
      card.setAttribute('aria-hidden','true');
      const caption=document.createElement('div');
      caption.className='caption';
      caption.textContent=o.name;
      if(itemTags(o).length){
        const tags=document.createElement('span');
        tags.className='page-tags';
        caption.append(tags);
      }
      const content=document.createElement('div');
      content.className='body markdown-preview';
      content.style.fontSize=o.size+'px';
      content.innerHTML=renderMarkdown(o.body);
      card.append(caption,content);
      (viewport??document.body).append(card);
      try{
        // Layout dimensions are in canvas units, independent of the current zoom.
        o.w=Math.max(card.offsetWidth,content.scrollWidth+2);
        card.style.maxWidth='none';card.style.width=o.w+'px';
        o.h=Math.max(40,card.offsetHeight+2);
      }finally{card.remove();}
    }
    if(kind==='Table'){
      o.tableRows=Array.from({length:4},()=>Array<string>(4).fill(''));
      o.w=440;o.h=190;
    }
    if(kind==='Frame'){
      o.w=480;o.h=300;
      const frames=board.items.filter(item=>item.kind==='Frame');
      const usedColors=new Set(frames.map(frame=>frameColorFor(frame).toLowerCase()));
      const nextUnused=framePalette.find(color=>!usedColors.has(color));
      const previousColor=frames[0]?.frameBackground?.toLowerCase()??'';
      o.frameBackground=nextUnused??framePalette[(framePalette.indexOf(previousColor)+1)%framePalette.length];
      board.items.unshift(o);
    }else board.items.push(o);
    ids=[o.id];focusArea='canvas';change();return o;
  }
  async function importImages(files:File[],x=(width/2-tx)/zoom,y=(height/2-ty)/zoom,clipboard=false){
    if(!editing || !files.length)return;
    const owner=project,sourcePage=current;
    const active=()=>project===owner && current===sourcePage && editing;
    let failure='';
    for(const [i,input] of files.entries()){
      try{
        if(!active())return;
        sampleMemory(6,input.size);
        const {file,width:w0,height:h0}=await prepareClipboardImage(input,clipboard);
        if(!active())return;
        if(onlineProject && !await confirmOnlineFile(file.name,file.size))continue;
        if(!active())return;
        const stored=await storeImage(file);
        if(!active())return;
        const w=Math.min(360,w0);
        add('Image',{name:file.name,...stored,w,h:w*h0/w0+32,department:'Art',x:x+i*18,y:y+i*18});
      }catch(error){recordError('Image import',error);failure='Could not import '+input.name+'. '+String(error);}
    }
    if(failure && active())status=failure;
  }
  function readImageFile(file:File){
    return new Promise<string>((resolve,reject)=>{
        if(!['image/png','image/jpeg','image/gif','image/webp'].includes(file.type)){
          reject('Choose a PNG, JPEG, GIF or WebP image.');return;
        }
        const reader=new FileReader();
        reader.onload=()=>resolve(String(reader.result));
        reader.onerror=()=>reject('The image could not be read.');
        reader.readAsDataURL(file);
    });
  }
  let pageImageInput:HTMLInputElement;
  let pageImageTarget:Page|undefined;
  function choosePageImage(page:Page){
    if(!editing)return;
    pageImageTarget=page;
    menu=undefined;
    pageImageInput.click();
  }
  function removePageImage(page:Page){
    if(!editing || !page.coverImage)return;
    menu=undefined;
    commit();typingField=null;
    delete page.coverImage;
    change();
  }
  let coverSource:Item|undefined;
  function chooseCoverPage(object:Item){
    coverSource=object;linkPage=current;menu=undefined;
    ask('Set as page image');
  }
  async function setPageImage(page:Page,input:File|Item){
    const owner=project, previous=page.coverImage;
    const stillEditable=()=>editing && project===owner && owner.pages.includes(page) && page.coverImage===previous;
    try{
      const image=new Image();
      if(input instanceof File)image.src=await readImageFile(input);
      else if(input.attachment)image.src=await invoke<string>('attachment_image',{project:path,attachment:await materializeAttachment({...input.attachment},onlineProject?.repo)});
      else if(input.source)image.src=input.source;
      else throw Error('Image unavailable.');
      await image.decode();
      if(!stillEditable())return;
      const preview=document.createElement('canvas');
      const scale=Math.min(1,480/image.naturalWidth,270/image.naturalHeight);
      preview.width=Math.max(1,Math.round(image.naturalWidth*scale));
      preview.height=Math.max(1,Math.round(image.naturalHeight*scale));
      const context=preview.getContext('2d');
      if(!context)throw Error('Could not create an image preview.');
      context.fillStyle='#202020';
      context.fillRect(0,0,preview.width,preview.height);
      context.drawImage(image,0,0,preview.width,preview.height);
      commit();typingField=null;
      page.coverImage=preview.toDataURL('image/jpeg',.84);
      change();
    }catch(error){
      recordError('Set page image',error);
      if(stillEditable())status='Could not set the page image. '+String(error);
    }
  }
  function addPageLink(page:Page,position?:{x:number;y:number}){
    add('Page link',{...position,name:page.name,target:page.id,w:210,h:page.coverImage?150:84});
  }
  async function replaceImage(o:Item,file:File){
    if(busy)return;
    const owner=project,page=board,previous=o.source,attachment=o.attachment;
    const stillSelected=()=>editing && project===owner && board===page && active===o &&
      ids.length===1 && page.items.includes(o) && o.source===previous && o.attachment===attachment;
    try{
      const prepared=await prepareClipboardImage(file);

      if(!stillSelected())return;
      if(onlineProject && !await confirmOnlineFile(file.name,prepared.file.size))return;
      if(!stillSelected())return;
      cropEdit=undefined;
      const stored=await storeImage(prepared.file);
      if(!stillSelected())return;
      o.source=stored.source;
      o.attachment=stored.attachment;
      o.imageCrop=undefined;
      change();
    }catch(error){
      recordError('Replace image',error);
      if(stillSelected())status='Could not replace the image. '+String(error);
    }
  }
  function drop(e:DragEvent){
    e.preventDefault();if(!editing){status=readHint;return;}if(!e.dataTransfer)return;
    const r=viewport.getBoundingClientRect(),x=(e.clientX-r.left-tx)/zoom,y=(e.clientY-r.top-ty)/zoom;
    const p=project.pages.find(v=>v.id===e.dataTransfer!.getData('studio/page'));
    if(p)addPageLink(p,{x,y});
    else if(insertUrl(e.dataTransfer.getData('text/uri-list') || e.dataTransfer.getData('text/plain'),x,y))return;
    else void importImages([...e.dataTransfer.files],x,y);
  }
  function newProject(){if(androidViewer || download)return;section='';
    creationError='';draftUsers=[];draftName='';draftDescription='';draftCatalog=[];selectedTagPreset='';ask('New project');
  }
  function ask(type:string){dialogType=type;name='';dialog.showModal();}
  function renamePage(page:Page){
    if(!editing)return;
    pendingPage=page;
    menu=undefined;
    ask(page.folder?'Rename folder':'Rename page');
    name=page.name;
    void tick().then(()=>dialog.querySelector<HTMLInputElement>('.rename-page-input')?.select());
  }
  function applyPageName(){
    const page=pendingPage, next=name.trim();
    if(!editing || !page || !project.pages.includes(page) || !next)return;
    if(next!==page.name){
      commit();typingField=null;
      page.name=next;
      change();
    }
    dialog.close();
  }
  type UnsavedAction='exit'|'close'|'open'|'create'|'reload';
  type UnsavedChoice='save'|'discard'|'cancel';
  const unsavedLabels:Record<UnsavedAction,{action:string;save:string}> = {
    exit:{action:'closing Tenkivo',save:'Save and Close'},
    close:{action:'closing the project',save:'Save and Close'},
    open:{action:'opening another project',save:'Save and Open'},
    create:{action:'creating a new project',save:'Save and Continue'},
    reload:{action:'reloading from GitHub',save:'Save and Reload'},
  };
  let unsavedDialog:HTMLDialogElement;
  let unsavedAction=$state<UnsavedAction>('exit');
  let resolveUnsaved:((choice:UnsavedChoice)=>void)|undefined;
  function finishUnsaved(choice:UnsavedChoice){
    const resolve=resolveUnsaved;
    resolveUnsaved=undefined;
    unsavedDialog.close();
    resolve?.(choice);
  }
  async function confirmUnsaved(action:UnsavedAction){
    if(busy || projectTransition || resolveUnsaved)return false;
    if(!dirty)return true;
    unsavedAction=action;
    const choice=await new Promise<UnsavedChoice>(resolve=>{
      resolveUnsaved=resolve;
      unsavedDialog.showModal();
    });
    if(choice==='cancel')return false;
    if(choice==='save'){
      if(action==='exit')showClosing=true;
      if(action==='close')await startProjectTransition('Closing project…');
      await saveFile();
      return !dirty;
    }
    clearTimeout(recoveryTimer);recoveryTimer=undefined;
    await removeDraft(projectViewKey(true),recoverySession).catch(reportRecoveryError);
    return true;
  }
  async function closeProject(){
    if(busy || projectTransition || resolveUnsaved)return;
    try{
      if(!await confirmUnsaved('close'))return;
      await startProjectTransition('Closing project…');
      openingEditPending=false;
      download=undefined;stopDrawing();welcome=true;welcomeError='';path='';onlineProject=undefined;status='';editing=false;
      project=initial;current=initial.pages[0].id;resetViews();resetEdits(true);
      inline='';frameOnly='';titleId='';playing='';range=undefined;marquee=undefined;
      gesture=undefined;drag=undefined;liveBox=undefined;
      localStorage.removeItem('studio-last');
      localStorage.removeItem(lastOnlineProjectKey);
      await checkRecent();
    }finally{projectTransition='';}
  }
  async function named(){
    if(dialogType==='New project'){
      if(busy || !validUsers || !draftName.trim() || invalidDraftTags())return;
      if(!await confirmUnsaved('create'))return;
      busy=true;creationError='';
      try{
        const p=page('Overview');
        const next:typeof initial={version:1,users:draftUsers.map(u=>({...u,name:u.name.trim()})),name:draftName.trim(),description:draftDescription.trim(),catalog:saveDraftTags(),pages:[p]};
        const location=isTauri()?await save({defaultPath:next.name+'.tkv',filters:fileFilters}):'';
        if(location===null)return;
        if(location)await invoke('save_project',{path:location,document:JSON.stringify(next)});
        openingEditPending=false;
        project=next;path=location;onlineProject=undefined;welcome=false;editorId='';editing=false;resetViews();await navigate(p);resetEdits(!!location);rememberProject(location);status='Project created';dialog.close();selectEditor(true);
      }catch(error){creationError=String(error);recordError('Create project',error);}
      finally{busy=false;}
      return;
    }
    if(!name.trim())return;
    const p=page(name.trim());
    p.parentId=pageParent;
    if(createAsFolder)p.folder=true;
    project.pages.push(p);await navigate(p);
    change();dialog.close();
  }
  type StoredPage=Page & {canvasFile:string};
  type Download={images:Map<string,string>;remote:OnlineProject;groups:Map<string,StoredPage[]>;blobs:Record<string,string>;live:Map<string,string>;archive?:()=>void;total:number;done:number;error:string};

  const waitingCanvas=$derived(!!download?.groups.has(download.live.get(current)??''));
  async function startOnlineLoad(raw:string,remote:OnlineProject){
    const manifest=JSON.parse(raw);
    if(manifest.version!==2){await load(raw,'',remote);return;}
    const groups=new Map<string,StoredPage[]>(), live=new Map<string,string>();
    const blobs=manifest.canvasBlobs;
    function placeholder(p:StoredPage){
      const key=p.canvasFile;
      if(!/^[a-f0-9]{64}$/.test(key) || !/^[a-f0-9]{40}$/.test(blobs?.[key]))throw Error('Invalid canvas index.');
      if(!groups.has(key))groups.set(key,[]);
      groups.get(key)!.push(p);
      const {canvasFile,connections,...head}=p;
      return {...head,items:[]};
    }
    const skeleton:Project={...manifest,version:1,pages:manifest.pages.map((p:StoredPage)=>{live.set(p.id,p.canvasFile);return placeholder(p);}),
      trash:manifest.trash?.map(placeholder),pageHistory:manifest.pageHistory?.map((v:PageVersion)=>({...v,page:placeholder(v.page as StoredPage)}))};
    delete (skeleton as Project & {canvasBlobs?:unknown}).canvasBlobs;
    delete (skeleton as Project & {historicAssets?:unknown}).historicAssets;
    const job:Download={images:new Map(),remote,groups,blobs,live,total:groups.size,done:0,error:'',archive:()=>{project.trash=manifest.trash;project.pageHistory=manifest.pageHistory;}};
    download=job;
    try{await load(JSON.stringify(skeleton),'',remote,true);}
    catch(error){download=undefined;throw error;}
    void fetchCanvases(job);
  }
  async function fetchCanvases(job:Download){
    try{
      while(job.groups.size && download===job){
        const selected=job.live.get(current);
        const key=selected && job.groups.has(selected)?selected:job.groups.keys().next().value!;
        const items=JSON.parse(await invoke<string>('online_canvas',{repo:job.remote.repo,branch:job.remote.branch,key,blob:job.blobs[key]}));
        if(download!==job)return;
        const rows=job.groups.get(key)!;
        for(const row of rows){
          const {canvasFile,...head}=row;
          const page={...head,items:rows.length===1?items:shareSnapshot(items)};
          const single:Project={version:1,name:'',pages:[{...page,parentId:undefined}]};
          migrateLegacyDiagrams(single);
          poolImages(single,job.images);
          if(!validProject(single))throw Error('Invalid canvas: '+row.name);
          Object.assign(row,single.pages[0],{parentId:head.parentId});
          delete (row as Partial<StoredPage>).canvasFile;
        }
        // Match live and archived entries independently; a page can have many revisions.
        for(const p of project.pages){
          if(job.live.get(p.id)===key)Object.assign(p,rows.find(r=>r.id===p.id)!);
        }
        job.groups.delete(key);
        job={...job,done:job.done+1};
        download=job;
        if(job.live.get(current)===key){await tick();if(download===job && job.live.get(current)===key)fit();}
      }
      if(download!==job)return;
      // History and trash retain their own metadata even when they share a canvas body.
      if(job.archive)job.archive();
      checkOnlineAttachments(project);
      download=undefined;resetEdits(true);applyProjectOpeningMode();void checkRecovery();
    }catch(error){
      if(download!==job)return;
      download={...job,error:String(error)};recordError('Download project canvases',error);
    }
  }
  function poolImages(doc:Project,pool=new Map<string,string>()){
    function intern(value:string){
      const known=pool.get(value);
      if(known)return known;
      pool.set(value,value);
      return value;
    }
    for(const page of [...doc.pages,...doc.trash??[],...(doc.pageHistory??[]).map(v=>v.page)]){
      if(page.coverImage)page.coverImage=intern(page.coverImage);
      for(const item of page.items)if(item.source?.startsWith('data:image/'))item.source=intern(item.source);
    }
  }
  async function load(raw:string,location:string,remote?:OnlineProject,progressive=false){
    if(!raw.trim())throw Error('This project file is empty. Create a new project or open a saved copy.');
    await openingStage(55,'Reading pages…');
    const data:unknown=JSON.parse(raw);
    if(data && typeof data==='object' && 'pages' in data && Array.isArray(data.pages)){
      migrateLegacyDiagrams(data as Project);
    }
    await openingStage(75,'Checking project…');
    if(!validProject(data))throw Error('Unsupported or invalid project.');
    poolImages(data);
    if(remote)checkOnlineAttachments(data);
    await openingStage(90,'Preparing canvas…');
    if(!progressive)download=undefined;
    project=data;path=location;onlineProject=remote;welcome=false;
    if(remote)rememberOnlineProject(remote);else rememberProject(location);
    dirty=false;editorId='';editing=false;resetViews();await navigate(restoreProjectView());resetEdits(true);status='Project opened';
    openingEditPending=projectOpeningMode==='edit' && !openNextProjectInReadMode;
    openNextProjectInReadMode=false;
    applyProjectOpeningMode();
    await openingStage(100,'Project ready');
    if(!progressive)void checkRecovery();
    return true;
  }
  async function openFile(){
    if(!isTauri()){fileInput.click();return;}
    try{const f=await open({filters:[{name:'Tenkivo projects',extensions:['tkv']}]});if(f && await confirmUnsaved('open'))await openProjectWithProgress(()=>invoke<string>('open_project',{path:f}),f);}
    catch(e){recordError('Project file',e);status=String(e);if(welcome)welcomeError=status;}
  }
  const storedMinutes=Number(localStorage.getItem('autosave-minutes'));
  let autosaveMinutes=$state(Number.isInteger(storedMinutes) && storedMinutes>=1 && storedMinutes<=1440?storedMinutes:5);
  let autosaveEnabled=$state(localStorage.getItem('autosave-enabled')==='true');
  $effect(()=>{
    localStorage.setItem('autosave-enabled',String(autosaveEnabled));
    localStorage.setItem('autosave-minutes',String(autosaveMinutes));
    if(!autosaveEnabled || welcome || !dirty || !isTauri())return;
    const timer=setInterval(()=>{
      if(canSaveProject && (path || onlineProject) && !closingWindow && !launching &&
        !gesture && !drag && !document.querySelector('dialog[open]'))void saveFile(false);
    },autosaveMinutes*60_000);
    return ()=>clearInterval(timer);
  });
  const markdownWrites=new WeakMap<Item,Promise<void>>();
  function syncMarkdown(note:Item,location:string,remote:OnlineProject|undefined):Promise<void>{
    const pending=markdownWrites.get(note);
    if(pending)return pending.then(()=>syncMarkdown(note,location,remote));
    const original=note.attachment,body=note.body;
    if(note.kind!=='Note' || note.markdownBaseline===undefined || note.markdownBaseline===body)return Promise.resolve();
    const attachment=localTextSource(note);
    if(!attachment)return Promise.resolve();
    const owner=project;
    const write=remote && attachment.shared
      ? invoke<Attachment>('stage_markdown',{repo:remote.repo,name:attachment.path,body})
      : invoke<Attachment>('save_markdown',{project:location,attachment,previous:note.markdownBaseline,body});
    const result=write.then(updated=>{
      if(project!==owner || note.attachment!==original)return;
      if(original)note.attachment=updated;
      note.markdownBaseline=body;change();
    }).finally(()=>markdownWrites.delete(note));
    markdownWrites.set(note,result);
    return result;
  }
  function finishMarkdown(note:Item){
    void syncMarkdown(note,path,onlineProject).catch(error=>{status=String(error);recordError('Save Markdown',error);});
  }
  let saveError=$state('');
  async function saveFile(manual=true){
    if(androidViewer || download)return;
    if(busy)return;busy=true;
    try{
      const remote=onlineProject;
      if(remote && (!account || !remote.writable))throw Error('Sign in to GitHub with write access to save this project.');
      const recoveryKey=projectViewKey(true);
      const location=isTauri() && !remote?(path || await save({defaultPath:project.name+'.tkv',filters:fileFilters})):'';
      if(isTauri() && !remote && !location)return;
      for(const page of project.pages)for(const note of page.items){
        if(note.kind==='Note' && note.markdownBaseline!==undefined)await syncMarkdown(note,location??'',remote);
      }
      const snapshot=snapshotForSave();
      if(remote || location)await compactSaveDocument(snapshot.document,location??'',remote?.repo);
      if(remote)checkOnlineAttachments(snapshot.document);
      const raw=JSON.stringify(snapshot.document);
      if(remote){
        const {sha}=await invoke<{sha:string}>('online_save',{repo:remote.repo,branch:remote.branch,sha:remote.sha,document:raw});
        onlineProject={...remote,sha};
      }else if(location){await invoke('save_project',{path:location,document:raw});path=location;rememberProject(location);saveProjectView();}
      else{const a=document.createElement('a');const url=URL.createObjectURL(new Blob([raw]));a.href=url;a.download=project.name+'.tkv';a.click();setTimeout(()=>URL.revokeObjectURL(url),1000);}
      acceptSaved(snapshot);
      if(!dirty)void removeDraft(recoveryKey,recoverySession).catch(reportRecoveryError);else {fullRecovery=true;queueRecovery();}
      status=remote?'Project saved to GitHub':'Project saved';
    }catch(e){
      recordError('Project file',e);status=String(e);
      if(onlineProject && status.startsWith('Online save conflict:'))ask('Online save conflict');
      else if(manual && !welcome){saveError=status;ask('Save failed');}
      if(welcome)welcomeError=status;
    }finally{busy=false;}
  }
  let closingWindow=false;
  let projectTransition=$state('');
  let openingPercent=$state(0),openingLabel=$state('');
  const projectOpening=$derived(projectTransition==='Opening project…' || projectTransition==='Refreshing project…');
  async function openingStage(percent:number,label:string){
    if(!projectOpening)return;
    openingPercent=percent;openingLabel=label;
    await new Promise(resolve=>setTimeout(resolve,32));
  }
  async function startProjectTransition(message:string){
    if(projectTransition===message)return;
    openingPercent=0;openingLabel='Loading project data…';projectTransition=message;
    // Give the overlay a chance to paint before parsing or resetting the project.
    await new Promise(resolve=>setTimeout(resolve,32));
  }
  async function openProjectWithProgress(read:()=>Promise<string>,location:string){
    await startProjectTransition('Opening project…');
    try{await load(await read(),location);}
    finally{projectTransition='';}
  }
  let showClosing=$state(false);
  let closeQueued=$state(false);
  $effect(()=>{
    if(closeQueued && !busy){
      closeQueued=false;
      showClosing=false;
      void exitApp();
    }
  });
  async function exitApp(){
    if(busy || closingWindow)return;
    closingWindow=true;
    try{
      if(!await confirmUnsaved('exit'))return;
      showClosing=true;
      await presence.leave();
      await getCurrentWindow().destroy();
    }catch(error){
      status='Could not close Tenkivo: '+String(error);
      recordError('Close Tenkivo',error);
    }finally{closingWindow=false;showClosing=false;}
  }
  let exporter:ExportDialog;
  async function ensureExportSaved(){
    if(onlineProject){status='Use File → Save as Local before creating a project archive.';return false;}
    await saveFile();
    return !!path && !dirty;
  }
  async function convertExternal(paths:string[]){
    if(!path && !await ensureExportSaved())throw Error('Choose a project location before copying files.');
    const copies=await invoke<{attachment:Attachment}[]>('import_attachments',{project:path,paths,local:true});
    if(copies.length!==paths.length)throw Error('Some files could not be copied.');
    const replacements=new Map(paths.map((file,i)=>[file,copies[i].attachment]));
    for(const p of [...project.pages,...project.trash??[],...(project.pageHistory??[]).map(v=>v.page)])for(const o of p.items){
      if(!o.attachment || o.attachment.local)continue;
      const copy=replacements.get(o.attachment.path);
      if(copy)o.attachment=copy;
    }
    change();
    if(!await ensureExportSaved())throw Error(status || 'Unable to save the updated references.');
  }
  function keys(e:KeyboardEvent){
    if(androidViewer || download)return;
    if((showClosing || projectTransition) && !document.querySelector('dialog[open]')){e.preventDefault();return;}
    if(cropping && !document.querySelector('dialog[open]')){
      if(e.key==='Escape' || (e.key==='Enter' && !e.ctrlKey && !e.metaKey && !e.altKey)){
        e.preventDefault();finishCrop(e.key==='Enter');return;
      }
    }
    const target=e.target as HTMLElement;
    if((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase()==='a'){
      if(target.closest?.('textarea,input:is([type=text],[type=search],[type=url],[type=email],[type=tel],[type=password],:not([type])),[contenteditable]:not([contenteditable=false])'))return;
      e.preventDefault();
      if(!welcome && !folderIndex && !drawingMode && !document.querySelector('dialog[open]')){
        selectedConnection='';frameOnly='';focusArea='canvas';
        ids=board.items.filter(object=>matchesTags(itemTags(object),filters)).map(object=>object.id);
      }
      return;
    }
    if(e.key==='Control' && lastMove){
      if(!e.repeat)moveObjects(lastMove,true);
      return;
    }
    if(e.key==='Alt' && !welcome && editing && !drawingMode && !document.querySelector('dialog[open]')){
      e.preventDefault();altHeld=true;return;
    }
    if(e.key==='Escape' && (wire || selectedConnection)){
      e.preventDefault();wire=undefined;selectedConnection='';return;
    }
    if(welcome || (e.target as HTMLElement).closest?.('audio,video'))return;
    if(drawingMode && !document.querySelector('dialog[open]')){
      if(e.key==='Escape'){e.preventDefault();stopDrawing();menu=undefined;return;}
      if(e.key==='Enter' && !e.ctrlKey && !e.metaKey && !e.altKey){
        if(target.closest?.('.background-options'))return;
        e.preventDefault();if(!e.repeat)acceptDrawing();return;
      }
    }
    if(e.key==='Escape' && (menu || fileMenu?.open || githubMenu?.open)){
      menu=undefined;
      if(fileMenu)fileMenu.open=false;
      if(githubMenu)githubMenu.open=false;
      return;
    }
    if(e.key==='Escape' && historyMenu?.open){historyMenu.open=false;historyMenu.querySelector('summary')?.focus();return;}
    if(document.querySelector('dialog[open]'))return;
    if((e.target as HTMLElement).closest?.('.object-title-input')){
      if((e.ctrlKey || e.metaKey) && e.key.toLowerCase()==='s' && active){
        e.preventDefault();finishTitle(active,true);void saveFile();
      }
      return;
    }
    const key=e.key.toLowerCase();
    if(!welcome && (e.ctrlKey || e.metaKey) && key==='f'){e.preventDefault();openSearch();return;}
    if(editing && active?.kind==='Note' && (e.ctrlKey||e.metaKey) && (e.target as HTMLElement).closest('textarea,[contenteditable]') && range?.id===active.id && range.start!==range.end){
      const style=({b:'bold',i:'italic',u:'underline'} as Record<string,NoteStyle>)[key];
      if(style){e.preventDefault();formatNote(style);return;}
      if(key==='k'){e.preventDefault();chooseLink(range);return;}
    }
    if((e.ctrlKey || e.metaKey) && !e.altKey && (key==='z' || key==='y')){
      e.preventDefault();restoreEdit(key==='y' || e.shiftKey?1:-1);return;
    }
    if(e.key==='Escape'){commit();frameOnly='';menu=undefined;gesture=undefined;liveBox=undefined;drag=undefined;marquee=undefined;}
    if((e.target as HTMLElement).closest('input,textarea,select,[contenteditable]') && e.key==='Delete')return;
    if(!editing && e.key==='Delete' && (ids.length || focusArea==='tree')){e.preventDefault();status=readHint;return;}
    if((e.ctrlKey||e.metaKey) && e.shiftKey && ['ArrowLeft','ArrowRight'].includes(e.key)){e.preventDefault();travel(e.key==='ArrowLeft'?-1:1);return;}
    if(editing && e.key==='Delete' && !e.repeat){e.preventDefault();const focusedPage=(e.target as HTMLElement).closest<HTMLElement>('[data-page]')?.dataset.page;
      if(menu?.page || (focusArea==='tree' && focusedPage))requestDelete(menu?.page??project.pages.find(p=>p.id===focusedPage)??board);
      else if(selectedConnection)deleteConnection();
      else if(ids.length)removeObjects();return;}
    if(editing && active && (e.ctrlKey||e.metaKey) && e.key.toLowerCase()==='k'){
      e.preventDefault();
      if(e.target instanceof HTMLTextAreaElement && e.target.selectionEnd>e.target.selectionStart)
        chooseLink({start:e.target.selectionStart,end:e.target.selectionEnd});
      else chooseLink();
      return;
    }
    if((e.ctrlKey||e.metaKey) && e.key.toLowerCase()==='s'){e.preventDefault();void saveFile();return;}
    if((e.target as HTMLElement).closest('input,textarea,select,[contenteditable]') || e.ctrlKey || e.metaKey || e.altKey)return;
    if(e.key.toLowerCase()==='f')fit();
    if(e.key.toLowerCase()==='e' && !e.repeat)toggleEdit();
    if(e.key==='Escape'){inline='';ids=[];}
  }
  onMount(()=>{
    const openingModeStartup=isTauri()?invoke<boolean>('should_reset_opening_mode_prompt').then(reset=>{
      if(!reset)return;
      resetOpeningModePrompt();
      openNextProjectInReadMode=true;
    }).catch(()=>{}):undefined;

    const memoryTimer=isTauri() && !androidViewer?setInterval(()=>sampleMemory(0),5000):undefined;
    let diagnosticsTimer:ReturnType<typeof setInterval>|undefined;
    let collectingDiagnostics=false;
    const collect=()=>{
      if(collectingDiagnostics)return;
      collectingDiagnostics=true;
      void collectNativeDiagnostics().catch(()=>clearInterval(diagnosticsTimer))
        .finally(()=>{collectingDiagnostics=false;});
    };
    if(isTauri()){diagnosticsTimer=setInterval(collect,2000);collect();}
    if(isTauri())void invoke<string|null>('github_client_id').then(id=>{configuredClientId=id??'';}).catch(()=>{});
    let restoreFrame:number|undefined;
    const githubRestore=isTauri()?new Promise<void>(resolve=>{
      restoreFrame=requestAnimationFrame(()=>{
        if(restoreSkipped)resolve();
        else void restoreGitHubAccount().finally(resolve);
      });
    }):undefined;
    if(isTauri())void getVersion().then(version=>{
      appVersion=version;
      recordActivity('Startup','Tenkivo '+version+' started.');
    }).catch(error=>{
      appVersion='Unavailable';
      recordError('Startup version',error);
    });
    else recordActivity('Startup','Tenkivo browser preview started.');
    const listener=isTauri()?getCurrentWebview().onDragDropEvent(({payload})=>{
      if(welcome || folderIndex || !viewport || payload.type!=='drop')return;
      const r=viewport.getBoundingClientRect(),x=payload.position.x/devicePixelRatio-r.left,y=payload.position.y/devicePixelRatio-r.top;
      if(x>=0 && y>=0 && x<=r.width && y<=r.height)offerFiles(payload.paths,(x-tx)/zoom,(y-ty)/zoom);
    }).catch(error=>{recordError('Drag and drop listener',error);return undefined;}):undefined;
    updateChecksActive=isTauri();
    if(updateChecksActive)void invoke<boolean>('update_status').then(failed=>{
      if(failed){
        status='Update could not replace the executable. Close other copies and try again.';
        recordError('Updates',status);
        scheduleUpdateCheck();
      }else void checkUpdates();
    }).catch(()=>{void checkUpdates();});
    if(openingModeStartup)void openingModeStartup.then(()=>invoke<string|null>('startup_project')).then(async file=>{
      if(file){await openRecent(file);return;}
      if(startup==='last'){
        const remote=readLastOnlineProject();
        if(remote){
          await githubRestore;
          if(!welcome || busy || launching || dialog.open || restoreSkipped || startup!=='last')return;
          if(account)await accessOnline('open',remote.repo,remote.branch);
          else welcomeError='Sign in to GitHub to reopen '+remote.repo+'.';
          if(!welcome)return;
        }else{
          const local=localStorage.getItem('studio-last');
          if(local){await openRecent(local);return;}
        }
      }
      await checkRecent();
    }).catch(()=>void checkRecent());
    else void checkRecent();
    const before=(e:BeforeUnloadEvent)=>{if(dirty){e.preventDefault();e.returnValue='';}};
    const refresh=()=>{if(welcome)void checkRecent();};
    window.addEventListener('focus',refresh);
    const closeListener=isTauri()?getCurrentWindow().onCloseRequested(event=>{
      event.preventDefault();
      if(closingWindow || resolveUnsaved)return;
      if(busy){closeQueued=true;showClosing=true;return;}
      void exitApp();
    }).catch(error=>{recordError('Window close listener',error);return undefined;}):undefined;
    if(!isTauri())window.addEventListener('beforeunload',before);
    return ()=>{
      presence.setTarget(null);
      window.removeEventListener('focus',refresh);updateChecksActive=false;clearTimeout(updateTimer);++signInAttempt;clearTimeout(signInTimer);++restoreAttempt;++discoveryAttempt;if(restoreFrame!==undefined)cancelAnimationFrame(restoreFrame);clearInterval(memoryTimer);clearInterval(diagnosticsTimer);void listener?.then(stop=>stop?.()).catch(error=>recordError('Drag and drop listener',error));window.removeEventListener('beforeunload',before);
      void closeListener?.then(stop=>stop?.()).catch(error=>recordError('Window close listener',error));
    };
  });
</script>

{#snippet tagEditor()}
  {#each draftCatalog as tag,index (tag.id)}
    <div class="department-editor" data-draft-tag={tag.id} class:tag-drop-target={tagDropTarget===tag.id && draggedTag!==tag.id}>
      <button type="button" class="tag-grip" title="Drag to reorder, or use the arrow keys" aria-label={'Reorder '+tag.name}
        onpointerdown={event=>{
          if(event.button!==0 || !event.isPrimary)return;
          draggedTag=tag.id;
          event.currentTarget.setPointerCapture(event.pointerId);
        }}
        onpointermove={trackTagDrop} onpointerup={finishTagDrag} onlostpointercapture={clearTagDrag}
        onkeydown={event=>{
          if(event.key!=='ArrowUp' && event.key!=='ArrowDown')return;
          event.preventDefault();event.stopPropagation();moveDraftTag(index,event.key==='ArrowUp'?-1:1);
        }}>⠿</button>
      <button type="button" class="tag-color-trigger" aria-label={'Color for '+tag.name} popovertarget={'tag-color-'+tag.id}
        onclick={event=>positionColorPopup(event,'tag-color-'+tag.id)}>
        <span class="background-sample" style:--swatch={tag.color}></span>
      </button>
      {@render colorPopup('tag-color-'+tag.id,tag.color,false,color=>{if(draftCatalog.includes(tag))tag.color=color;})}
      <input required aria-label="Tag name" bind:value={tag.name}/>
      <button type="button" title="Remove tag" aria-label={'Remove '+tag.name} onclick={()=>draftCatalog=draftCatalog.filter(other=>other.id!==tag.id)}>×</button>
    </div>
  {/each}
  <button class="add-project-entry" type="button" onclick={()=>draftCatalog.push({id:crypto.randomUUID(),name:'New tag',color:'#8888bb'})}>Add New Tag</button>
  <label class="tag-preset-picker">Tag preset
    <select bind:value={selectedTagPreset} onchange={()=>excludedPresetTags=[]}>
      <option value="">Choose a preset</option>
      {#each Object.keys(tagPresets) as preset}<option value={preset}>{preset}</option>{/each}
    </select>
  </label>
  {#if selectedTagPreset}
    {#if presetPreview.length}
      <fieldset class="tag-preset-preview">
        <legend>Tags to add</legend>
        {#each presetPreview as name (name)}
          <label>
            <input type="checkbox" checked={!excludedPresetTags.includes(name)}
              onchange={event=>excludedPresetTags=event.currentTarget.checked
                ? excludedPresetTags.filter(tag=>tag!==name):[...excludedPresetTags,name]}/>
            {name}
          </label>
        {/each}
      </fieldset>
    {:else}
      <p>All tags from this preset are already in the project.</p>
    {/if}
    <button class="add-project-entry" type="button" disabled={!selectedPresetTags.length} onclick={applyTagPreset}>Add Preset Tags</button>
  {/if}
{/snippet}

{#snippet updatesButton()}
  <button class="update-button" aria-label={updateLabel} title={updateLabel} disabled={!isTauri() || (!release && (checking || cooldown))} onclick={openUpdates}>
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4"/></svg>
    {#if release}<span class="update-badge" aria-hidden="true"></span>{/if}
  </button>
{/snippet}

{#snippet logsButton()}
  {@const label=diagnostics.unreadErrors?'Editor logs · '+diagnostics.unreadErrors+' new '+(diagnostics.unreadErrors===1?'error':'errors'):'Editor logs'}
  <button class="update-button" aria-label={label} title={label} onclick={()=>showLogs()}><svg viewBox="0 0 24 24" aria-hidden="true"><rect x="4" y="3" width="16" height="18" rx="2"/><path d="M8 8h8M8 12h8M8 16h5"/></svg>
    {#if diagnostics.unreadErrors}<span class="update-badge log-badge" aria-hidden="true"></span>{/if}
  </button>
{/snippet}

{#snippet gitHubAccountButton()}
  {#if isTauri()}
    {#if restoringAccount}
      {#if !welcome}{@render githubRestoreProgress()}{/if}
    {:else if restoreSkipped && !welcome}
      <button onclick={()=>restoreGitHubAccount()}>Reconnect to GitHub</button>
    {:else}
      <button title="GitHub account" onclick={showGitHubAccount}>{account?'@'+account.login:'Sign in with GitHub'}</button>
    {/if}
  {/if}
{/snippet}

{#snippet githubRestoreProgress()}
  <div class="github-startup-status">
    <span role="status">Restoring your GitHub session…</span>
    <button onclick={skipGitHubRestore}>Skip for now</button>
  </div>
{/snippet}

{#snippet discoverableProjects()}
  <div class="row"><h3>Available projects</h3><button disabled={discovering || busy} onclick={discoverProjects}>Refresh</button></div>
  {#if discovering}
    <div class="github-startup-status"><span role="status">Finding your GitHub projects…</span><button onclick={stopDiscovery}>Cancel search</button></div>
  {:else if discoveryPaused}<p role="status">Search cancelled. Select Refresh to try again.</p>{/if}
  {#if discoveryError}<p role="alert">{discoveryError}</p>{/if}
  {#each discoveredProjects as entry (entry.repo)}
    <div class="recent-project">
      <button disabled={busy || launching} onclick={()=>accessOnline('open',entry.repo)}><strong>{entry.repo}</strong></button>
      <span>{entry.writable?'Can edit':'Read only'}</span>
    </div>
  {:else}
    {#if !discovering && !discoveryPaused && !discoveryError}<p>Online projects appear here after you accept their GitHub invitation.</p>{/if}
  {/each}
{/snippet}

{#snippet closePanel(close:()=>void,disabled=false)}
  <button type="button" class="close-panel" title="Close" aria-label="Close" {disabled} onclick={close}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4 4 8 8m0-8-8 8"/></svg></button>
{/snippet}
{#snippet tagDots(tags:Department[], floating=false)}
  {#if tags.length}
    <span class="page-tags" class:floating-tags={floating} title={tags.map(d=>names[d]).join(', ')} aria-label={tags.map(d=>names[d]).join(', ')}>
      {#each tags as d}<i style:background={colors[d]}></i>{/each}
    </span>
  {/if}
{/snippet}

{#snippet colorControls(color:string,disabled:boolean,apply:(color:string)=>void,reset?:()=>void,preview?:(color?:string)=>void)}
    <div class="background-presets" role="group" aria-label="Color presets">
      {#each framePalette as preset}
        <button type="button" title={preset} aria-label={'Use '+preset} aria-pressed={color.toLowerCase()===preset}
          {disabled} style:--swatch={preset} onclick={()=>apply(preset)}></button>
      {/each}
    </div>
    <ColorDiagram {color} {disabled} {apply}/>
    <div class="background-controls">
      <label>Custom color<input type="text" {disabled} value={color} maxlength="7" aria-label="Custom hex color" style:--swatch={color}
        oninput={event=>{const value=event.currentTarget.value;if(/^#[0-9a-f]{6}$/i.test(value))preview?.(value);}}
        onchange={event=>{const input=event.currentTarget;const value='#'+input.value.replace(/^#/,'');if(/^#[0-9a-f]{6}$/i.test(value))apply(value);else input.value=color;}}
        onblur={()=>preview?.()}/></label>
      {#if screenPicker || windowsColorPicker}
        <button class="color-action color-eyedropper" type="button" disabled={disabled || pickingColor}
          title="Pick from screen" aria-label="Pick from screen" onclick={()=>pickScreenPixel(apply)}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m14 6 3-3a2.8 2.8 0 0 1 4 4l-3 3m-6-6 8 8m-6-6L4 16l-1 5 5-1 10-10"/></svg>
        </button>
      {/if}
      {#if reset}<button class="color-action" type="button" {disabled} onclick={reset}>Reset</button>{/if}
    </div>
    {#if pickingColor && windowsColorPicker}<small role="status">Click a pixel · Esc to cancel</small>{/if}
{/snippet}

{#snippet colorPopup(id:string,color:string,disabled:boolean,apply:(color:string)=>void,reset?:()=>void,preview?:(color?:string)=>void)}
  <div class="background-options" {id} popover="auto">{@render colorControls(color,disabled,apply,reset,preview)}</div>
{/snippet}

{#snippet backgroundPicker(items:Item[], pickerId:string, contextual=false)}
  {@const field=items[0].kind==='Frame'?'frameBackground':'backgroundColor'}
  {@const common=commonValue(items,item=>item[field]?.toLowerCase())}
  {@const color=common.value??(field==='frameBackground'?frameColorFor(items[0]):'#808080')}
  {@const owner=project}
  {@const eligible=()=>owner===project && items.every(item=>picked.includes(item))}
  {@const update=(value?:string)=>{
    backgroundPreview=undefined;
    if(!eligible() || items.every(item=>item[field]===value))return;
    updateSelection(items,item=>{if(value)item[field]=value;else delete item[field];});
  }}
  {@const pendingColor=backgroundPreview?.items.includes(items[0])?backgroundPreview.color:undefined}
  {@const swatch=pendingColor??(common.mixed?undefined:color)}
  {@const preview=(value?:string)=>{
    if(value && eligible())backgroundPreview={items,color:value};
    else if(backgroundPreview?.items===items)backgroundPreview=undefined;
  }}
  {#if contextual}
    <ContextFlyout label={common.mixed?'Background color (mixed)':'Background color'} {swatch} disabled={!editing}>
      <div class="context-color-controls">{@render colorControls(color,!editing,update,()=>update(),preview)}</div>
    </ContextFlyout>
  {:else}
    <div class="background-picker">
      <button type="button" class="background-trigger" popovertarget={pickerId} onclick={event=>positionColorPopup(event,pickerId)}>
        <span class="background-sample" class:mixed-swatch={common.mixed && !pendingColor} style:--swatch={swatch} aria-hidden="true"></span>
        Background color{#if common.mixed} <small>Mixed</small>{/if}
      </button>
      {@render colorPopup(pickerId,color,!editing,update,()=>update(),preview)}
    </div>
  {/if}
{/snippet}

{#snippet imageTitle(images:Item[])}
  {@const common=commonValue(images,image=>image.showTitle!==false)}
  <label class="check image-title"><input type="checkbox" disabled={!editing} checked={common.value===true}
    indeterminate={common.mixed} onchange={e=>{
      const show=e.currentTarget.checked;
      updateSelection(images,image=>{image.showTitle=show;});
    }}/> Show title</label>
{/snippet}
{#snippet objectTagFields()}
    <fieldset disabled={!editing}>
      <label><input type="checkbox" checked={picked.length>0 && picked.every(o=>o.inheritDepartment)}
        indeterminate={picked.some(o=>o.inheritDepartment) && picked.some(o=>!o.inheritDepartment)}
        onchange={e=>inheritTags(e.currentTarget.checked)}/> Inherit from page</label>
      {#each catalog as d (d.id)}
        {@const count=picked.filter(o=>itemTags(o).includes(d.id)).length}
        <label><input type="checkbox" checked={count>0 && count===picked.length} indeterminate={count>0 && count<picked.length}
          onchange={e=>toggleObjectTag(d.id,e.currentTarget.checked)}/><i class="department-dot" style:background={d.color}></i>{d.name}</label>
      {/each}
    </fieldset>
{/snippet}
<svelte:window oncopy={e=>copyObjects(false,e)} oncut={e=>copyObjects(true,e)} onpaste={paste} onpointermove={e=>pagePointerMove(e)} onpointerup={e=>pagePointerMove(e,true)} onpointercancel={()=>{pagePointer=undefined;draggingPage='';treeDrop='';}} onkeydown={keys} onkeyup={e=>{if(e.key==='Alt')altHeld=false;if(e.key==='Control' && lastMove)moveObjects(lastMove,e.ctrlKey);}} onblur={()=>{altHeld=false;guides=[];lastMove=undefined;wire=undefined;cancelCanvasDock();}} oncontextmenu={e=>e.preventDefault()} onpointerdown={e=>{if(!(e.target as HTMLElement).closest('.app-menu'))menu=undefined;if(historyMenu && !historyMenu.contains(e.target as Node))historyMenu.open=false;if(fileMenu && !fileMenu.contains(e.target as Node))fileMenu.open=false;if(githubMenu && !githubMenu.contains(e.target as Node))githubMenu.open=false;}}/>
<div class="studio" data-theme={theme} class:launcher={welcome} class:android-viewer={androidViewer} class:downloading={!!download}>
  {#if showClosing || projectTransition}
    <div class="closing-overlay"><div class="project-progress"><span role="status">{showClosing?'Closing '+appName+'…':projectTransition}</span>{#if projectOpening}<span>{openingLabel} · {openingPercent}%</span><progress max="100" value={openingPercent} aria-label="Opening project"></progress>{:else}<progress aria-label={showClosing?'Closing '+appName:projectTransition}></progress>{/if}</div></div>
  {/if}
  {#if welcome}
    <main class="welcome">
      <div class="welcome-head"><h1><img src={tenkivoIcon} alt="" width="48" height="48"/>{appName}</h1><div class="app-actions">{@render gitHubAccountButton()}{#if !androidViewer}<button title="Settings" aria-label="Settings" onclick={()=>settings.showModal()}>⚙</button>{@render updatesButton()}{@render logsButton()}{:else}{@render updatesButton()}{/if}</div></div>
      {#if status}<p role="status">{status}</p>{/if}
      {#if welcomeError}<p role="alert">{welcomeError}</p>{/if}
      <div class="welcome-projects">
        <section class="welcome-project-panel">
          <h2>Local projects</h2>
          <div class="welcome-actions">
            {#if !androidViewer}<button disabled={launching || busy} onclick={newProject}>New local project…</button>{/if}
            <button disabled={launching || busy} onclick={openFile}>Open local project…</button>
          </div>
          <h3>Recent local projects</h3>
          {#each recent as entry (entry.path)}
            {@const state=availability[entry.path]??'Checking…'}
            <div class="recent-project"><button disabled={launching || busy || state!=='Available'} onclick={()=>openRecent(entry.path)}><strong>{entry.name}</strong><small>{entry.path}</small></button>
              <span class:available={state==='Available'}><b aria-hidden="true">{state==='Available'?'✓':state==='Checking…'?'…':'⚠'}</b> {state}</span>
              <div class="recent-project-actions">
                <button type="button" disabled={/Android|iPhone|iPad/i.test(navigator.userAgent)} aria-label={'Open folder for '+entry.name} onclick={()=>openRecentFolder(entry.path)}>Open Folder</button>
                <button type="button" aria-label={'Remove '+entry.name+' from the list'} onclick={()=>forgetProject(entry.path)}>Remove from list</button>
              </div>
            </div>
          {:else}<p>No recent local projects.</p>{/each}
        </section>
        {#if isTauri()}
          <section class="welcome-project-panel">
            <h2>Online projects</h2>
            <div class="welcome-actions">
              {#if !androidViewer}<button disabled={launching || busy || restoringAccount} onclick={()=>showOnline('create')}>New online project…</button>{/if}
              <button disabled={launching || busy || restoringAccount} onclick={()=>showOnline('open')}>Open online project…</button>
            </div>
            {#if restoringAccount}{@render githubRestoreProgress()}
            {:else if account}{@render discoverableProjects()}
            {:else if restoreSkipped}
              <p role="status">GitHub was skipped for now. Local projects are ready.</p>
              <button class="github-reconnect" onclick={()=>restoreGitHubAccount()}>Reconnect to GitHub</button>
            {:else}<p>Sign in with GitHub to use online projects.</p>{/if}
          </section>
        {/if}
      </div>
    </main>
  {:else}
  {#if androidViewer || download}
    <header class="viewer-header">
      {#if androidViewer}<button onclick={()=>mobilePages.showModal()}>☰ Pages</button>{/if}
      <strong title={project.name}>{project.name}</strong>
      {@render updatesButton()}
      <button onclick={closeProject}>Close</button>
    </header>
    <dialog class="viewer-pages" bind:this={mobilePages} aria-label="Project pages">
      <div class="row"><h2>Pages</h2><button aria-label="Close pages" onclick={()=>mobilePages.close()}>×</button></div>
      {#each visiblePageRows as {p,depth} (p.id)}
        <div class="tree-row" style:padding-left={Math.min(depth,6)*12+'px'}>
          {#if branchesWithChildren.has(p.id)}
            <button class="viewer-branch" aria-expanded={!collapsedBranches.has(p.id)}
              aria-label={(collapsedBranches.has(p.id)?'Expand ':'Collapse ')+p.name} onclick={()=>toggleBranch(p.id)}>{collapsedBranches.has(p.id)?'▸':'▾'}</button>
          {/if}
          <button class="page" class:chosen={p.id===current} data-page={p.id}
            onclick={()=>{mobilePages.close();void navigate(p);}}>{p.folder?'📁':'▧'} <span class="page-name">{p.name}</span></button>
        </div>
      {/each}
    </dialog>
  {:else}
  <header>
    <nav><details class="file-menu" bind:this={fileMenu} ontoggle={event=>{if(event.currentTarget.open && githubMenu)githubMenu.open=false;}}>
      <summary>File</summary><div class="file-list">
        <button disabled={busy} onclick={()=>{fileMenu.open=false;newProject();}}>New Local Project…</button>
        {#if isTauri()}<button disabled={busy || restoringAccount} onclick={()=>{fileMenu.open=false;showOnline('create');}}>New Online Project…</button>{/if}
        <hr/>
        <button disabled={busy} onclick={()=>{fileMenu.open=false;void openFile();}}>Open Local Project…</button>
        {#if isTauri()}<button disabled={busy || restoringAccount} onclick={()=>{fileMenu.open=false;showOnline('open');}}>Open Online Project…</button>{/if}
        <hr/>
        <button disabled={!canSaveProject} onclick={()=>{fileMenu.open=false;void saveFile();}}>Save</button>
        <button disabled={busy || !!download} onclick={()=>{fileMenu.open=false;void checkRecovery(true);}}>Local recovery…</button>
        {#if onlineProject}
          <button disabled={busy} onclick={()=>{fileMenu.open=false;void saveAsLocal();}}>Save as Local…</button>
        {:else if isTauri()}
          <button disabled={busy || restoringAccount} onclick={()=>{fileMenu.open=false;showOnline('save');}}>Save as Online…</button>
        {/if}
        <hr/>
        <button disabled={busy} onclick={()=>{fileMenu.open=false;exporter.show();}}>Export as PDF…</button>
        <hr/>
        <button disabled={busy} onclick={()=>{fileMenu.open=false;void closeProject();}}>Close Project</button>
      </div></details>
      <button disabled={!canSaveProject} title={onlineProject && !canSaveProject && !busy?'GitHub write access is required':dirty?'Save unsaved changes':'Save project'} onclick={()=>void saveFile()}>{dirty?'Save *':'Save'}</button>
      {#if onlineProject}
        <details class="file-menu" bind:this={githubMenu} ontoggle={event=>{if(event.currentTarget.open && fileMenu)fileMenu.open=false;}}>
          <summary>GitHub</summary>
          <div class="file-list">
            <button disabled={busy || restoringAccount} onclick={()=>{if(githubMenu)githubMenu.open=false;refreshOnlineProject();}}>Refresh Project</button>
            <button onclick={()=>{
              if(githubMenu)githubMenu.open=false;
              const repo=onlineProject?.repo;
              if(repo)void invoke('open_web',{url:'https://github.com/'+repo.split('/').map(encodeURIComponent).join('/')})
                .catch(error=>{status='Could not open the GitHub repository. '+String(error);});
            }}>Open Repository</button>
          </div>
        </details>
      {/if}

      <button onclick={()=>projectMap.show()}>Project map</button>
    </nav>
    <ProjectMap bind:this={projectMap} {project} identity={projectViewKey()} {objectLink} navigate={openSearchResult}/>
    <div class="app-actions">
      {@render gitHubAccountButton()}
      <button aria-label="Keyboard shortcuts" title="Keyboard shortcuts" onclick={()=>ask('Keyboard shortcuts')}><svg viewBox="0 0 24 24" aria-hidden="true"><rect x="2" y="5" width="20" height="14" rx="3"/><path d="M5 9h2m2 0h2m2 0h2m2 0h2M5 12h2m2 0h2m2 0h2m2 0h2M8 15h8"/></svg></button>
      <button class="settings-button" aria-label="Settings" title="Settings" onclick={()=>settings.showModal()}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m10 3-.6 2.3-2 .9-2.1-.8-2 3.4L5 10.4v2.8l-1.7 1.6 2 3.5 2.2-.8 2 .9.5 2.2h4l.6-2.2 2-.9 2.1.8 2-3.5-1.7-1.6v-2.8l1.7-1.6-2-3.4-2.2.8-2-.9L14 3z"/><circle cx="12" cy="12" r="3"/></svg></button>
      {@render updatesButton()}
      {@render logsButton()}
    </div>
  </header>
  <div class="project-tools"><div class="filters"><button class:chosen={!filters.length} onclick={()=>setFilters([])}>All</button>{#each departments as d}<button aria-pressed={filters.includes(d)} class:chosen={filters.includes(d)} onclick={()=>setFilters(filters.includes(d)?filters.filter(v=>v!==d):[...filters,d])}><i style:background={colors[d]}></i>{names[d]}</button>{/each}</div>
    <button class="mode-switch" class:edit={editing} class:read-mode={!editing} onclick={toggleEdit} title={editing?'Switch to read mode (E)':'Enable editing (E)'}>{#if !editing}<svg aria-hidden="true" width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7"><rect x="4" y="8" width="12" height="9" rx="2"/><path d="M6.5 8V6a3.5 3.5 0 0 1 7 0v2"/></svg>{/if}{editing?'Editing · '+(editor?.name??''):'Read mode'}</button>
  </div>
  {/if}
  <div class="workspace">
  {#if !androidViewer && !download}
  <DockPanel name="AI Image Generator" panelClass="ai-images" rank={dockOrder.indexOf('ai-images')} slot={collapsedSlot('ai-images',imagesSide)} onreorder={reorderDock} bind:side={imagesSide} bind:open={imagesOpen}>
    {#key projectViewKey()}
      <AiImages enabled={editing && !folderIndex} destination={()=>{const page=board;
        return (source,name,w,h)=>{
          if(page!==board || !editing || folderIndex)return false;
          const size=Math.min(360,w);
          return !!add('Image',{source,name,w:size,h:size*h/w+32});
        };
      }}/>
    {/key}
  </DockPanel>
  <DockPanel name="AI Chat" panelClass="ai-chat" rank={dockOrder.indexOf('ai-chat')} slot={collapsedSlot('ai-chat',aiSide)} onreorder={reorderDock} bind:side={aiSide} bind:open={aiOpen}>
    {#key projectViewKey()}<AiChat identity={projectViewKey()}/>{/key}
  </DockPanel>
  <DockPanel name="Search" panelClass="search-panel" rank={dockOrder.indexOf('search-panel')} slot={collapsedSlot('search-panel',searchSide)} onreorder={reorderDock} bind:side={searchSide} bind:open={searchOpen}>
      <label>Search project<input type="search" placeholder="Pages, objects, notes or cells" bind:this={searchInput} bind:value={searchQuery}
        onkeydown={e=>{
          if(e.key!=='Enter' || e.isComposing)return;
          const result=searchResults.find(result=>!result.filtered);
          if(result){e.preventDefault();void openSearchResult(result.to);}
        }}/></label>
      <label>Result type
        <select bind:value={searchType}>
          <option value="all">All types</option>
          <option value="pages">Pages</option>
          <option value="folders">Folders</option>
          <option value="objects">Objects</option>
        </select>
      </label>
      <label>Tag
        <select value={activeSearchTag??''} onchange={event=>searchTag=event.currentTarget.value}>
          <option value="">All tags</option>
          {#each catalog as tag (tag.id)}<option value={tag.id}>{tag.name}</option>{/each}
        </select>
      </label>
      <div class="project-search-results">
        {#each searchResults as result}
          <div class="search-result-row" title={result.filtered ? result.path+'\nHidden by tag filters' : result.path}>
            <button class="reference-result" disabled={result.filtered}
              onclick={()=>openSearchResult(result.to)}><strong>{result.label}</strong><small>{result.detail}</small></button>
          </div>
        {:else}{#if searchQuery.trim() || activeSearchTag}<small>No matches</small>{/if}{/each}
      </div>
  </DockPanel>
  {/if}
  {#if !androidViewer}
  <DockPanel name="Pages" panelClass="sidebar" rank={dockOrder.indexOf('sidebar')} slot={collapsedSlot('sidebar',pagesSide)} onreorder={reorderDock} bind:side={pagesSide} bind:open={pagesOpen}>
    <div class="project-heading"><h2>{project.name}</h2><button aria-label="Project settings" title="Project settings" disabled={!!download} onclick={projectOptions}>⚙</button></div>
    <div class="pages-tools"><span class="section">Pages</span><button title="Add root page" aria-label="Add root page" disabled={!editing} onclick={()=>newPage()}>+</button></div>
    <div class="page-scroll">
    {#each visiblePageRows as {p,depth} (p.id)}
      {@const unreadCount=unreadComments(p)+p.items.reduce((count,o)=>count+unreadComments(o),0)}
      <div class="tree-row" style:padding-left={depth*17+'px'} class:ancestor={!matchesTags(pageTags.get(p.id)??[],filters)}>
      {#if branchesWithChildren.has(p.id)}
        {@const expanded=!collapsedBranches.has(p.id)}
        <button class="page-branch" aria-expanded={expanded} aria-label={(expanded?'Collapse ':'Expand ')+p.name} onclick={()=>toggleBranch(p.id)}><span aria-hidden="true">▸</span></button>
      {:else}<span class="page-branch" aria-hidden="true"></span>{/if}
      <button class="page" aria-pressed={selectedPages.includes(p.id)} class:chosen={selectedPages.includes(p.id)} data-drop={treeDrop.startsWith(p.id+' ')?treeDrop.split(' ').at(-1):''}
        onpointerdown={e=>pageDown(e,p)} draggable={editing && !isTauri()} ondragstart={e=>{draggingPage=p.id;e.dataTransfer?.setData('studio/page',p.id);}}
        ondragend={()=>{treeDrop='';draggingPage='';}} ondragover={e=>{if(editing && draggingPage){e.preventDefault();treeDrop=p.id+' '+placement(e);}}}
        ondrop={e=>movePage(e,p)} oncontextmenu={e=>{focusArea='tree';if(!selectedPages.includes(p.id)){selectedPages=[p.id];pageAnchor=p.id;}context(e,p);}} data-page={p.id} onfocus={()=>focusArea='tree'}
        onkeydown={e=>{if(e.key==='F2'){e.preventDefault();e.stopPropagation();if(editing)renamePage(p);else status=readHint;}}}
        onclick={e=>selectTreePage(e,p)}><span aria-hidden="true">{p.folder?'📁':'▧'}</span><span class="page-name">{p.name}</span></button>
      {@render tagDots(pageTags.get(p.id)??[])}
      {#if unreadCount}<button class="unread-comments" title="Read unread comments" aria-label={'Unread comments on '+p.name} onclick={()=>showComments(unreadComments(p)?p:p.items.find(o=>unreadComments(o))!)}>● {unreadCount}</button>{/if}
      {#if editorsByPage.get(p.id)?.length}
        {@const editors=editorsByPage.get(p.id)!}
        <span class="page-editors" title={editingNotice(editors)} role="img" aria-label={editingNotice(editors)}>
          {#each editors.slice(0,3) as editor (editor.user_id)}
            <span class="page-editor-avatar">
              {editor.login.slice(0,1).toUpperCase()}
              <img src={'https://avatars.githubusercontent.com/u/'+editor.user_id+'?s=40'} alt="" width="18" height="18" onerror={event=>{event.currentTarget.setAttribute('hidden','');}}/>
            </span>
          {/each}
          {#if editors.length>3}<small>+{editors.length-3}</small>{/if}
        </span>
      {/if}
      <button class="page-child" disabled={!editing} title={'Add child page to '+p.name} aria-label={'Add child page to '+p.name} onclick={()=>newPage(p)}>+</button></div>
    {/each}
    {#if draggingPage}<button class="root-drop" ondragover={e=>e.preventDefault()} ondrop={e=>movePage(e)}>Move to project root</button>{/if}
    </div>
    <details class="page-trash"><summary><svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15M10 9v9m4-9v9"/></svg>Trash ({project.trash?.length??0})</summary>
      <div>{#each project.trash??[] as p}<button disabled={!editing} onclick={()=>restorePage(p)}>Restore: {p.name}</button>{:else}<small>Trash is empty.</small>{/each}</div>
      {#if project.trash?.length}
        <button class="empty-trash" disabled={!editing} onclick={()=>ask('Empty trash')}>Empty trash…</button>
      {/if}
    </details>
  </DockPanel>
  {/if}
  <main><div class="boardhead"><div><div class="canvas-label">
    <span class="section">{folderIndex?'Folder':'Canvas'}</span>
    {#if board.folder && board.items.length}<button onclick={()=>{ids=[];folderCanvas=folderIndex?current:'';}}>{folderIndex?'View canvas':'Folder contents'}</button>{/if}
    <span class="editing-presence" aria-live="polite">{#if editorsByPage.get(current)?.length}{editingNotice(editorsByPage.get(current)!)}{/if}</span>
    {#if !androidViewer && !download && !editing}<span class="read-caption">Editing is locked</span><button class="enable-edit" onclick={toggleEdit}>Enable editing <kbd>E</kbd></button>{/if}
  </div><h1>{board.name}</h1></div></div>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="canvas-area" data-toolbar-side={androidViewer?'bottom':canvasToolbarSide} bind:this={canvasArea}>
    {#if waitingCanvas}<div class="pending-canvas" role="status">{download?.error ? "Canvas unavailable" : "Loading canvas…"}</div>{:else if folderIndex}
      <div class="folder-index">
        {#if board.description?.trim() || editing}
          <div class="folder-description">
            {#if editing}
              <label>Description<textarea bind:value={board.description} oninput={change} placeholder="Describe this folder…" rows="3"></textarea></label>
            {:else}<p>{board.description}</p>{/if}
          </div>
        {/if}
        <section class="folder-section">
        <div class="folder-section-heading"><h2>Contents</h2>{#if editing}<button class="folder-action" onclick={()=>newPage(board)}>Add child page…</button>{/if}</div>
        {#each pageRows.filter(row=>row.p.parentId===current) as row (row.p.id)}
          <button class="folder-entry" onclick={()=>navigate(row.p)}><span aria-hidden="true">{row.p.folder?'📁':'▧'}</span> {row.p.name}</button>
        {:else}<p>{project.pages.some(p=>p.parentId===current)?'No children match the current filters.':'This folder is empty.'}</p>{/each}
        </section>
        {@render references(true)}
        {#if !androidViewer && !download}{@render conversations(board,true)}{/if}
      </div>
    {:else}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="viewport" class:drawing-mode={drawingMode} bind:this={viewport} bind:clientWidth={width} bind:clientHeight={height} oncontextmenu={e=>{if(!androidViewer)canvasMenu(e);}} onwheel={wheel} onpointerdown={androidViewer?viewerDown:down} onpointermove={androidViewer?viewerMove:move} onpointerup={androidViewer?viewerEnd:up} onlostpointercapture={e=>{if(androidViewer)viewerEnd(e);}} onpointercancel={e=>{if(androidViewer){viewerEnd(e);return;}guides=[];lastMove=undefined;wire=undefined;stroke=undefined;drag=undefined;gesture=undefined;liveBox=undefined;marquee=undefined;commit();}} ondragover={e=>e.preventDefault()} ondrop={drop}>
      {#if cropping}
        <div class="drawing-toolbar" role="group" aria-label="Image crop">
          <span>Crop image</span>
          <button onclick={()=>{if(cropping)cropping.area={x:0,y:0,width:1,height:1};}}>Reset</button>
          <button onclick={()=>finishCrop(true)}>Apply <kbd>Enter</kbd></button>
          <button onclick={()=>finishCrop(false)}>Cancel <kbd>Esc</kbd></button>
        </div>
      {:else if drawingMode}
        <div class="drawing-input"></div>
        <div class="drawing-toolbar" role="group" aria-label="Drawing tools">
          <button type="button" class="drawing-color-trigger" popovertarget="drawing-color"
            onclick={event=>positionColorPopup(event,'drawing-color')}>
            <span class="background-sample" style:--swatch={brushColor} aria-hidden="true"></span>Color
          </button>
          {@render colorPopup('drawing-color',brushColor,false,value=>brushColor=value)}
          <label>Size <input type="range" min="1" max="32" bind:value={brushSize}/><output>{brushSize}</output></label>
          <button onclick={acceptDrawing}>Done</button>
          <button onclick={stopDrawing}>Cancel <kbd>Esc</kbd></button>
        </div>
      {/if}
      <div class="world" style:transform={'translate('+tx+'px,'+ty+'px) scale('+zoom+')'}>
        {#each visible as o (o.id)}
          {@const destination=objectLink(o)}
          {@const linkImage=o.kind==='Page link' && destination?pageImages.get(destination.pageId):undefined}
          {@const preview=backgroundPreview?.items.includes(o)?backgroundPreview.color:undefined}
          {@const headerColor=o.kind==='Frame'?(preview??frameColorFor(o)):(preview??o.backgroundColor)}
          {@const media=o.attachment && mediaKind(o.attachment)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div data-id={o.id} class="object" class:drawing-object={o.kind==='Drawing'} class:image-mat={o.kind==='Image' && o.showTitle===false && !!headerColor} class:frame={o.kind==='Frame'} class:selected={ids.includes(o.id)} oncontextmenu={e=>{if(!androidViewer){focusArea='canvas';context(e,undefined,o);}}} style:left={o.x+'px'} style:top={o.y+'px'} style:width={o.w+'px'} style:height={o.h+'px'} style:transform={'rotate('+(o.rotation??0)+'deg)'} style:--card-color={headerColor} style:--card-text={headerColor && frameHeaderText(headerColor)} ondblclick={e=>{if(!androidViewer)void activate(o,e);}}>
            {#if o.kind==='Image'}
              {@const draft=cropping?.item===o?cropping.area:undefined}
              {@const onCrop=(area:ImageCrop)=>{if(cropping?.item===o)cropping.area=area;}}
              {#if o.attachment}
                <AttachmentImage repo={onlineProject?.repo} project={path} attachment={o.attachment} name={o.name}
                  crop={o.imageCrop} {draft} {onCrop} {zoom} rotation={o.rotation}/>
              {:else if o.source}
                <CanvasImage src={o.source} name={o.name} crop={o.imageCrop} {draft} {onCrop} {zoom} rotation={o.rotation}/>
              {/if}
            {/if}
            {#if o.drawing}<DrawingStroke drawing={o.drawing}/>{/if}
            {#if o.kind!=='Drawing' && (o.kind!=='Image' || o.showTitle!==false)}<div class="caption"><span class="caption-title">{#if editing && titleId===o.id}<input class="object-title-input" aria-label="Object title" bind:value={titleDraft}
              onblur={()=>finishTitle(o,true)} onkeydown={e=>{if(e.key==='Enter' || e.key==='Escape'){e.preventDefault();e.stopPropagation();finishTitle(o,e.key==='Enter');}}}/>
              {:else}{#if o.kind==='Frame'}▣　{:else if o.kind==='Page link'}↗　{/if}{o.name}{/if}</span>{#if editing && active?.id===o.id && frameOnly===o.id}<small>Frame only</small>{/if}{@render tagDots(itemTags(o))}</div>
            {:else}{@render tagDots(itemTags(o),true)}{/if}
            {#if linkImage}<CanvasImage src={linkImage} name={o.name} {zoom}/>{/if}
            {#if o.kind==='Attachment' && o.attachment && media}
              <MediaPlayer kind={media} project={path} attachment={o.attachment} name={o.name} repo={onlineProject?.repo}/>
            {:else if o.kind==='Attachment'}<small>{o.attachment?.folder?'Folder':'File'} · {o.attachment?.local?'Project copy':'Linked original'}</small>{/if}
            {#if o.url}
              {@const video=videoId(o.url)}
              {#if video && playing===o.id}<iframe title={o.name} src={'https://www.youtube-nocookie.com/embed/'+video+'?autoplay=1'} referrerpolicy="strict-origin-when-cross-origin" allow="autoplay; encrypted-media; picture-in-picture" allowfullscreen></iframe>
              {:else if video}<button onclick={()=>playing=o.id}>▶ Play video</button>{/if}
              <small>↗ {webAddress(o.url)?.hostname}</small>{#if o.body}<div class="body">{o.body}</div>{/if}
            {/if}
            {#if o.kind==='Table' && o.tableRows}<div class="table-preview"><TableEditor rows={o.tableRows} selected={editing && active?.id===o.id} update={rows=>{o.tableRows=rows;change();}}/></div>{/if}
            {#if o.kind==='Note'}
              {#if o.markdown && inline===o.id}
                <textarea class="body markdown-editor" aria-label="Edit Markdown" value={o.body}
                  onselect={e=>remember(o,e.currentTarget)} oninput={e=>updateText(o,e.currentTarget)} onblur={()=>{inline='';finishMarkdown(o);}}></textarea>
              {:else if o.markdown}
                <div class="body markdown-preview" style:font-size={o.size+'px'} use:markdownLinks>{@html renderMarkdown(o.body)}</div>
              {:else if inline===o.id}
                <div class="body rich-editor" contenteditable="plaintext-only" role="textbox" aria-multiline="true" aria-label="Edit note" tabindex="0"
                  use:richNote={{parts:textParts(o),select:(start,end)=>{range={id:o.id,start,end};},edit:(value,start)=>{editBody(o,value,start);if(!o.styles?.length && !o.textLinks?.length && looksLikeMarkdown(value)){o.markdown=true;void tick().then(()=>viewport.querySelector<HTMLTextAreaElement>('.markdown-editor')?.focus());}change();}}}
                  use:fitText={{enabled:o.autoFit,size:o.size,text:o.body}} onblur={()=>{inline='';finishMarkdown(o);}}></div>
              {:else}
                <div class="body" use:fitText={{enabled:o.autoFit,size:o.size,text:o.body}}>{#each textParts(o) as part}<span style={part.css}>{#if part.to}<button class="inline-link" title={labelFor(part.to)} onclick={()=>follow(part.to!)}>{part.text}</button>{:else}{part.text}{/if}</span>{/each}</div>
              {/if}
            {/if}
            {#if !androidViewer && !download && o.threads?.length}<button class="comment-pin" title="Open conversations" aria-label={'Open conversations on '+o.name} onclick={()=>showComments(o)}>
              <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M4 3.5h12a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1-1.5 1.5H8L3 18v-4a2 2 0 0 1-1-1.7V5a1.5 1.5 0 0 1 2-1.5Z"/></svg></button>{/if}
            {#if destination}<button class="object-link" title={'Open '+labelFor(destination)} aria-label={'Open '+labelFor(destination)} onclick={()=>follow(destination)}>↗</button>{/if}
          </div>
        {/each}
        <svg class="canvas-connections" width="1" height="1" aria-label="Canvas connections">
          <defs><marker id="canvas-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="5" markerHeight="5" orient="auto"><path d="M0 0L10 5L0 10Z" fill="context-stroke"/></marker></defs>
          {#each arrows as arrow (arrow.id)}
            <path d={arrow.path} class="connection-line" class:chosen={selectedConnection===arrow.id} marker-end="url(#canvas-arrow)"/>
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <path d={arrow.path} class="connection-hit" onpointerdown={e=>{if(e.button===0){e.stopPropagation();selectConnection(arrow.id);}}}/>
          {/each}
          {#if previewArrow}<path d={previewArrow} class="connection-line chosen" marker-end="url(#canvas-arrow)"/>{/if}
        </svg>
        {#each guides as guide}
          {@const vertical=guide.axis==='x'}
          <div class="snap-guide" aria-hidden="true" style:left={(vertical?guide.position:guide.start)+'px'} style:top={(vertical?guide.start:guide.position)+'px'} style:width={(vertical?1/zoom:guide.end-guide.start)+'px'} style:height={(vertical?guide.end-guide.start:1/zoom)+'px'}></div>
        {/each}
        {#if editing && !drawingMode && !cropping && (altHeld || wire)}
          {#each visible as o (o.id)}
            {#each portSides as side}
              {@const port=portPosition(o,side)}
              <button class="connection-port" data-port-object={o.id} data-port-side={side}
                class:target-port={wire?.target?.objectId===o.id && wire?.target?.side===side}
                aria-label={'Connect '+o.name+' '+side} style:left={port.x+'px'} style:top={port.y+'px'}
                style:--port-size={14/zoom+'px'} onpointerdown={e=>beginConnection(e,{objectId:o.id,side})}></button>
            {/each}
          {/each}
        {/if}
        {#if draftStrokes.length || stroke}
          <div class="drawing-preview"><DrawingStroke drawing={{width:1,height:1,strokes:stroke?[...draftStrokes,stroke]:draftStrokes}}/></div>
        {/if}
        {#if marquee}<div class="marquee" style:left={Math.min(marquee.x,marquee.endX)+'px'} style:top={Math.min(marquee.y,marquee.endY)+'px'} style:width={Math.abs(marquee.endX-marquee.x)+'px'} style:height={Math.abs(marquee.endY-marquee.y)+'px'}></div>{/if}
        {#if box && editing && !drawingMode && !cropping}
          <div class="handles" class:group={picked.length>1} style:left={box.x+'px'} style:top={box.y+'px'} style:width={box.w+'px'} style:height={box.h+'px'} style:transform={'rotate('+(box.rotation??0)+'deg)'} style:--unit={1/zoom+'px'}>
            {#each ['nw','ne','sw','se','rotate'] as handle}
              <button class={'handle '+handle} aria-label={handle==='rotate'?'Rotate object':'Resize '+handle} title={handle==='rotate'?'Drag to rotate':'Drag to resize'} onpointerdown={e=>beginHandle(e,handle)}></button>
            {/each}
          </div>
        {/if}
      </div>
    </div>
    {/if}
    <footer class="canvas-toolbar" aria-label="Canvas toolbar">
    {#if !androidViewer && !download}
    <button class="panel-grip canvas-toolbar-grip" aria-label="Move canvas toolbar"
      title="Drag the toolbar to a canvas edge, or use the arrow keys"
      onpointerdown={beginCanvasDock} onpointermove={moveCanvasDock} onpointerup={finishCanvasDock}
      onpointercancel={cancelCanvasDock} onlostpointercapture={cancelCanvasDock} onkeydown={canvasDockKey}>
      <span class="grip-dots" aria-hidden="true"></span>
    </button>
    {/if}
    <div class="navigation-tools">
    <button aria-label="Back" title="Back (Ctrl+Shift+Left)" disabled={cursor<=0} onclick={()=>travel(-1)}>←</button>
    <details class="nav-history" bind:this={historyMenu}>
      <summary aria-label="Navigation history" title="Navigation history">▾</summary>
      <div class="history-list">{#each history as entry,i}
        <button aria-current={i===cursor?'page':undefined} onclick={()=>travel(i-cursor)}>{project.pages.find(p=>p.id===entry.page)?.name??'Page'}{#if i===cursor}<span aria-hidden="true">✓</span>{/if}</button>
      {/each}</div>
    </details>
    <button aria-label="Forward" title="Forward (Ctrl+Shift+Right)" disabled={cursor>=history.length-1} onclick={()=>travel(1)}>→</button>
    </div>
    {#if !androidViewer && !download}<span class="divider" aria-hidden="true"></span>
    <button aria-label="Undo" title="Undo (Ctrl/Cmd + Z)" disabled={!editing || revision===0} onclick={()=>restoreEdit(-1)}>↶</button>
    <button aria-label="Redo" title="Redo (Ctrl/Cmd + Shift + Z)" disabled={!editing || revision>=revisionCount-1} onclick={()=>restoreEdit(1)}>↷</button>
    {/if}
    <div class="spacer"></div>
    {#if !folderIndex}<button aria-label="Zoom out" onclick={()=>scale(.8)}>−</button>
    <span>{Math.round(zoom*100)}%</span>
    <button aria-label="Zoom in" onclick={()=>scale(1.25)}>+</button>
    <button onclick={()=>fit()}>Fit {#if !androidViewer && !download}<kbd>F</kbd>{/if}</button>{/if}
    </footer>
    {#if dockDrag?.moving}
      {#each canvasEdges as edge}
        <div class="canvas-dock-target" class:over={dockDrag.target===edge} data-edge={edge} aria-hidden="true"></div>
      {/each}
    {/if}
    </div>
  </main>
  {#snippet references(inFolder=false)}
    <section class={inFolder?'folder-section':'inspector-section'}>
      {#if inFolder}<h2>Referenced by</h2>{:else}<h3>Referenced by</h3>{/if}
      {#each incomingReferences as source}<button class="reference-result" onclick={()=>follow(source.to)}>{source.label}</button>
      {:else}<small>No incoming links</small>{/each}
    </section>
  {/snippet}
  {#snippet conversations(subject:Item|Page,inFolder=false)}
      <section class={inFolder?'folder-section':'inspector-section inspector-threads'}>
        <div class:folder-section-heading={inFolder}>
          {#if inFolder}<h2>Conversations</h2>{:else}<h3>Conversations</h3>{/if}
          <button class="new-comment-thread" aria-label="New comment thread" disabled={!editing || !editor} onclick={()=>showComments(subject,null)}>New</button>
        </div>
        {#each subject.threads??[] as t (t.id)}
            {@const last=t.messages[t.messages.length-1]}
            <button class="thread-entry" onclick={()=>showComments(subject,t)}>
              <span class="thread-preview-title"><strong>{t.messages[0].text}</strong>{#if t.archived}<span class="archived-label">Archived</span>{/if}</span><small>{unread(t)?'Unread · ':''}{last.author} · {last.text}</small>
            </button>
        {/each}
      </section>
  {/snippet}
  {#if !androidViewer && !download}
  <DockPanel name="Inspector" panelClass="inspector" rank={dockOrder.indexOf('inspector')} slot={collapsedSlot('inspector',inspectorSide)} onreorder={reorderDock} bind:side={inspectorSide} bind:open={inspectorOpen}>
    {#if !folderIndex && selectedConnection && arrows.some(a=>a.id===selectedConnection)}<h2>Connection</h2><button disabled={!editing} onclick={deleteConnection}>Delete connection</button>
    {:else if !folderIndex && active}<h2>{active.kind}</h2>
      <section class="inspector-section"><h3>Properties</h3><fieldset disabled={!editing}>
      <label>Title<input bind:value={active.name} oninput={change}/></label>
      {#if active.kind==='Image'}{@render imageTitle([active])}{/if}
      {@render backgroundPicker([active],'inspector-background')}
      <details class="object-departments"><summary>Tags</summary>{@render objectTagFields()}</details>
      {#if active.kind==='Note'}<label>Text<textarea value={active.body}
        onbeforeinput={e=>beforeStart=e.currentTarget.selectionStart}
        onselect={e=>active && remember(active,e.currentTarget)} oninput={e=>active && updateText(active,e.currentTarget)} onblur={()=>{if(active)finishMarkdown(active);}}></textarea></label>
        <div class="note-format" role="group" aria-label="Selected text formatting">
          {#each noteStyles as style}<button title={style} aria-label={style} aria-pressed={!!range && active.styles?.some(s=>s.style===style && s.start<=range!.start && s.end>=range!.end) || false}
            disabled={range?.id!==active.id || range.start===range.end} onmousedown={e=>e.preventDefault()} onclick={()=>formatNote(style)}>{#if style==='bold'}<b>B</b>{:else if style==='italic'}<i>I</i>{:else}<u>U</u>{/if}</button>{/each}
          <button disabled={range?.id!==active.id || range.start===range.end} onmousedown={e=>e.preventDefault()} onclick={()=>chooseLink(range)}>Link…</button></div>
        {#each active.textLinks ?? [] as link}<button class="link-entry" title={labelFor(link.to)} onclick={()=>chooseLink(link)}>↗ {active.body.slice(link.start,link.end)}</button>{/each}
        <label class="check"><input type="checkbox" bind:checked={active.autoFit} onchange={change}/> Auto-fit text to box</label><label>Font size<input type="number" min="8" max="96" value={active.size} onchange={e=>{if(active){active.size=Math.max(8,Math.min(96,Number(e.currentTarget.value)||16));change();}}}/></label>{/if}
      <div class="dimensions">{#each ['w','h'] as key}<label>{key==='w'?'Width':'Height'}<input type="number" min="40" value={active[key as 'w'|'h']} onchange={e=>{if(active){active[key as 'w'|'h']=Math.max(40,Number(e.currentTarget.value)||40);change();}}}/></label>{/each}</div>
      <button onclick={()=>chooseLink()}>{objectLink(active)?'Edit object link':'Link object'}</button>
    </fieldset></section>
      {@render references()}{@render conversations(active)}
      {@const fileSource=localTextSource(active)}
      {#if fileSource}<section class="inspector-section inspector-file"><h3>File</h3><p>{fileSource.shared?'Shared file':fileSource.local?'Project copy':'Linked original'}<br>{fileSource.path}</p><div class="attachment-actions">
        <button disabled={!editing || copyingItem===active.id} onclick={()=>relink(active!)}>Relink…</button>
        <button onclick={()=>revealAttachment(active!)}>Open folder</button>
        {#if !fileSource.local}<button disabled={!editing || !!copyingItem} onclick={()=>active?.kind==='Note' && onlineProject?changeNoteFile(active,false):copyToProject(active!)}>{copyingItem===active.id?'Copying…':'Copy to project'}</button>{/if}
        {#if active.kind==='Note'}<button disabled={!editing || !!copyingItem || busy} onclick={()=>changeNoteFile(active!,true)}>Detach file</button>{/if}
      </div></section>
      {:else if active.kind==='Note' && isTauri()}<section class="inspector-section inspector-file"><h3>File</h3><div class="attachment-actions">
        <button disabled={!editing || !!copyingItem || busy} onclick={()=>changeNoteFile(active!,false)}>Create project file</button>
      </div></section>{/if}
    {:else if !folderIndex && imageSelection.length}
      {@const title=commonValue(imageSelection,item=>item.name)}
      {@const angle=commonValue(imageSelection,item=>(item.rotation??0)%360)}
      <h2>{imageSelection.length} images</h2>
      <section class="inspector-section"><h3>Properties</h3>
        <fieldset disabled={!editing}>
          <label>Title<input value={title.value??''} placeholder={title.mixed?'Mixed':undefined} onchange={event=>{
            const name=event.currentTarget.value;
            if(name!==title.value && (!title.mixed || name.trim()))updateSelection(imageSelection,item=>{item.name=name;});
          }}/></label>
          {@render imageTitle(imageSelection)}
          {@render backgroundPicker(imageSelection,'inspector-background')}
          <details class="object-departments"><summary>Tags</summary>{@render objectTagFields()}</details>
          <div class="dimensions">
            {#each ['w','h'] as field}
              {@const key=field as 'w'|'h'}
              {@const dimension=commonValue(imageSelection,item=>item[key])}
              <label>{key==='w'?'Width':'Height'}<input type="number" min="1" step="any"
                value={dimension.value} placeholder={dimension.mixed?'Mixed':undefined}
                onchange={event=>updateImageDimensions(key,event.currentTarget,dimension.value)}/></label>
            {/each}
          </div>
          <label>Rotation (°)<input type="number" step="any" value={angle.value} placeholder={angle.mixed?'Mixed':undefined}
            onchange={event=>updateImageDimensions('rotation',event.currentTarget,angle.value)}/></label>
          <div class="attachment-actions">
            <button onclick={()=>chooseLink()}>Link images…</button>
            {#if imageSelection.some(item=>item.imageCrop)}
              <button onclick={()=>updateSelection(imageSelection,item=>{delete item.imageCrop;})}>Reset crops</button>
            {/if}
          </div>
        </fieldset>
      </section>
    {:else if !folderIndex && picked.length>1}
      <h2>{picked.length} objects</h2><p>Move the selection or drag a handle to transform it.</p>
    {:else}
      <h2>{board.folder?'Folder details':'Page details'}</h2>
      <label>{board.folder?'Folder name':'Page name'}<input disabled={!editing} bind:value={board.name} oninput={change}/></label>
      <section class="inspector-section page-image-settings">
        <h3>Page image</h3>
        {#if board.coverImage}<img src={board.coverImage} alt=""/>{/if}
        <div class="attachment-actions">
          <button disabled={!editing} onclick={()=>choosePageImage(board)}>{board.coverImage?'Change image…':'Set image…'}</button>
          {#if board.coverImage}<button disabled={!editing} onclick={()=>removePageImage(board)}>Remove image</button>{/if}
        </div>
      </section>
      {#if board.folder}
        <label>Description<textarea disabled={!editing} bind:value={board.description} oninput={change} placeholder="Describe this folder…" rows="4"></textarea></label>
      {:else}
        <div class="stat">Objects <b>{board.items.length}</b></div><p>Select an object to inspect its properties.</p>
        {@render references()}{@render conversations(board)}
      {/if}
    {/if}
  </DockPanel>
  {/if}
  </div>
  {#if menu && !androidViewer && !download}
    {#key menu}
    <div class="app-menu" use:placeContextMenu={menu}>
      {#if menu.page}
        {@const target=menu.page}
        {#if target.id!==current}
          <button onclick={()=>{void navigate(target);menu=undefined;}}>{target.folder?'Open folder':'Open page'}</button>
          <hr/>
        {/if}
        <button disabled={!editing} onclick={()=>renamePage(target)}>Rename…</button>
        <button disabled={!editing} onclick={()=>choosePageImage(target)}>{target.coverImage?'Change image…':'Set image…'}</button>
        {#if target.coverImage}<button disabled={!editing} onclick={()=>removePageImage(target)}>Remove image</button>{/if}
        <ContextFlyout label="Tags" disabled={!editing}><div class="object-departments"><fieldset disabled={!editing}>
        {#if target.parentId}<label><input type="checkbox" checked={target.departments===undefined} onchange={e=>{target.departments=e.currentTarget.checked?undefined:[...pageTags.get(target.id)??[]];change();}}/> Inherit from parent</label>{/if}
        {#each catalog as d}<label><input type="checkbox" checked={pageTags.get(target.id)?.includes(d.id)??false} onchange={e=>togglePageTag(target,d.id,e.currentTarget.checked)}/><i class="department-dot" style:background={d.color}></i>{d.name}</label>{/each}
        </fieldset></div></ContextFlyout>
        <hr/>
        <button disabled={!editing} onclick={()=>{newPage(target);menu=undefined;}}>Add child page…</button>
        <button disabled={!editing} onclick={()=>convertPage(target)}>{target.folder?'Convert to page':'Convert to folder'}</button>
        <button onclick={()=>copyPage(target)}>{selectedPages.length>1?'Copy '+selectedPages.length+' pages':'Copy page'}</button>
        <button disabled={!editing || !pageClipboard} onclick={()=>void pastePage(target)}>{pageClipboard && pageClipboard.pages.length>1?'Paste '+pageClipboard.pages.length+' pages here':'Paste page here'}</button>
        <hr/>
        <button onclick={()=>showComments(target)}>Conversations…</button>
        <button onclick={()=>showPageHistory(target)}>View page history…</button>
        <button onclick={()=>{exporter.show(target);menu=undefined;}}>Export page as PDF…</button>
        <hr/>
        <button disabled={!editing} onclick={()=>requestDelete(target)}>Delete page…</button>
      {:else if menu.canvas}
          <ContextFlyout label="New" disabled={!editing}>
            <div>
              {#each ['Note','Image','Image placeholder','Frame','Drawing','Table','Page link','Web link',...(isTauri()?(onlineProject?['File']:['File','Folder']):[])] as kind}
                <button disabled={!editing} onclick={()=>insert(kind)}>{kind}{#if ['Image','Image placeholder','Page link','Web link','File','Folder'].includes(kind)}…{/if}</button>
              {/each}
            </div>
          </ContextFlyout>
        <hr/>
        <button disabled={!editing} onclick={()=>void pasteFromMenu(menu?.point)}>Paste</button>
        <hr/>
        <button onclick={()=>{menu=undefined;exporter.show(board);}}>Export page as PDF…</button>
      {:else}
        {@const linkedPage=active?.kind==='Page link'?objectLink(active):undefined}
        {#if active?.attachment || active?.url}<button onclick={()=>{menu=undefined;void openResource(active!);}}>Open</button>
        {:else if linkedPage && project.pages.some(page=>page.id===linkedPage.pageId)}
          <button onclick={()=>{menu=undefined;void follow(linkedPage);}}>Open linked page</button>
        {/if}
        <button onclick={()=>{fit();menu=undefined;}}>Focus selection</button>
        <hr/>
        {#if imageSelection.length}
          {@render imageTitle(imageSelection)}
          {@render backgroundPicker(imageSelection,'context-background',true)}
        {:else}
          {#if active?.kind==='Image'}{@render imageTitle([active])}{/if}
          {#if menu.item}{@render backgroundPicker([menu.item],'context-background',true)}{/if}
        {/if}
        {#if active?.kind==='Image' && menu.item}
          {@const image=menu.item}
          <button disabled={!editing} onclick={()=>chooseCoverPage(image)}>Set as page image…</button>
        {/if}
        <ContextFlyout label="Tags" disabled={!editing}><div class="object-departments">{@render objectTagFields()}</div></ContextFlyout>
        {#if active || imageSelection.length}<button disabled={!editing} onclick={()=>{menu=undefined;chooseLink();}}>{active?'Link object…':'Link images…'}</button>{/if}
        <hr/>
        {#if picked.length>1}
          <ContextFlyout label="Arrange" disabled={!editing}>
          <ContextFlyout label="Alignment">
          {#each ['Horizontal','Vertical'] as axis}
            <div class="align-group" role="group" aria-label={axis+' alignment'}><small>{axis} alignment</small><div>
              {#each [0,.5,1] as factor,i}
                {@const label='Align '+(axis==='Horizontal'?['left','horizontal center','right']:['top','vertical center','bottom'])[i]}
                <button disabled={!editing} aria-label={label} title={label} onclick={()=>align(axis==='Horizontal'?'x':'y',factor)}>
                  <svg aria-hidden="true" viewBox="0 0 24 24" width="19" height="19"><g transform={axis==='Vertical'?'translate(24 0) rotate(90)':undefined}>
                    <path d={'M'+(4+16*factor)+' 2v20'} stroke="currentColor" fill="none"/>
                    <rect x={4+6*factor} y="6" width="10" height="4" rx="1" fill="currentColor"/><rect x={4+2*factor} y="14" width="14" height="4" rx="1" fill="currentColor"/>
                  </g></svg>
                </button>
              {/each}
            </div></div>
          {/each}
          </ContextFlyout>
          <ContextFlyout label="Distribution">
            <div class="align-group">
              <button disabled={!editing || selectedRoots.length<3} onclick={()=>distribute('x')}>Horizontal</button>
              <button disabled={!editing || selectedRoots.length<3} onclick={()=>distribute('y')}>Vertical</button>
              <button disabled={!editing || selectedRoots.length<2} onclick={distributeGrid}>Grid</button>
            </div>
          </ContextFlyout>
          </ContextFlyout>
        {/if}
        <button disabled={!picked.length} onclick={()=>copyObjects(false)}>Copy</button>
        <button disabled={!editing || !picked.length} onclick={()=>copyObjects(true)}>Cut</button>
        <button disabled={!editing} onclick={()=>void pasteFromMenu()}>Paste</button>
        {#if menu.item}
          <hr/>
          <button onclick={()=>showComments(menu!.item!)}>Conversations…</button>
        {/if}
        <hr/>
        <button disabled={!editing} onclick={()=>removeObjects()}>Delete selection</button>
      {/if}
    </div>
    {/key}
  {/if}
  <div class="status" role="status"><i></i>{#if download}
    <progress aria-label="Loading project canvases" value={download.done} max={download.total}></progress>
    {#if download.error}<button title={download.error} onclick={()=>{if(download){download={...download,error:''};void fetchCanvases(download);}}}>Retry download</button>{:else}Loading canvases…{/if}
    <span>{download.done} / {download.total}</span>
    {:else if status==='PDF exported' && exportedPdf}
    <button class="export-result" title="Open exported PDF" onclick={()=>openExport(false)}>PDF exported ↗</button>
    <button class="export-result" onclick={()=>openExport(true)}>Open folder</button>
    {:else}{status || (onlineProject?'GitHub · '+onlineProject.repo:'Local project')}{/if} {#if !download}<span>{board.items.length} objects</span>{/if}</div>
  {/if}
  <dialog bind:this={fileDialog} oncancel={e=>{if(copying)e.preventDefault();}}>
    <h2>Add to canvas</h2><p>{incoming.length===1?incoming[0]:incoming.length+' items selected'}</p>
    {#if onlineProject}
      <p>Link text files to their originals on this device, or copy them to the repository. The note text is shared with the project either way.</p>
      {#if incoming.some(file=>!isTextFile(file))}<p>Other selected files will be copied to the repository.</p>{/if}
    {:else}<p>Copy files and folders beside the project, or keep a link to their original location.</p>{/if}
    {#if importError}<p role="alert">{importError}</p>{/if}
    <div class="dialog-actions">
      <button disabled={copying} onclick={()=>fileDialog.close()}>Cancel</button>
      <button disabled={copying} onclick={()=>attach(false)}>Link original</button>
      <button disabled={copying} onclick={()=>attach(true)}>{copying?'Adding…':onlineProject?'Copy to repository':'Copy to project'}</button>
    </div>
  </dialog>
  <dialog bind:this={recoveryDialog} aria-label="Local recovery" oncancel={event=>{
    if(recoveryAction || discardDrafts.length){event.preventDefault();if(!recoveryAction)discardDrafts=[];}
  }}>
    <h2>Local recovery</h2>
    {#if discardDrafts.length}
      <p>{discardDrafts.length===1?'Permanently discard this local recovery draft?':'Permanently discard all '+discardDrafts.length+' recovery drafts for this project?'}</p>
      <p>Your saved project and current edits will be kept.</p>
      <div class="dialog-actions">
        <button disabled={recoveryAction} onclick={()=>{discardDrafts=[];recoveryError='';}}>Cancel</button>
        <button disabled={recoveryAction} onclick={discardRecoveryDrafts}>{discardDrafts.length===1?'Discard draft':'Discard all drafts'}</button>
      </div>
    {:else}
      {#if recoverable.length}
        <p>These drafts are stored on this device. Restore one to review it before saving.</p>
        {#each recoverable as draft (draft.session)}
          <div class="recovery-draft-row">
            <time datetime={new Date(draft.updated).toISOString()}>{new Date(draft.updated).toLocaleString()}</time>
            <button disabled={recoveryAction || dirty || !canSaveProject} onclick={()=>recover(draft)}>Restore draft</button>
            <button disabled={recoveryAction} onclick={()=>{discardDrafts=[draft];recoveryError='';}}>Discard…</button>
          </div>
        {/each}
        {#if dirty}<p>Save your current changes before restoring a draft.</p>{/if}
      {:else}<p>No local recovery drafts for this project.</p>{/if}
      <div class="dialog-actions">
        {#if recoverable.length>1}<button disabled={recoveryAction} onclick={()=>{discardDrafts=recoverable;recoveryError='';}}>Discard all…</button>{/if}
        <button disabled={recoveryAction} onclick={()=>recoveryDialog.close()}>Close</button>
      </div>
    {/if}
    {#if recoveryError}<p role="alert">{recoveryError}</p>{/if}
  </dialog>
  <dialog bind:this={unsavedDialog} aria-labelledby="unsaved-dialog-title" oncancel={event=>{event.preventDefault();finishUnsaved('cancel');}}>
    <h2 id="unsaved-dialog-title">Save changes before {unsavedLabels[unsavedAction].action}?</h2>
    <p>Save your changes to “{project.name}”, or discard them to continue.</p>
    <div class="dialog-actions unsaved-actions">
      <button onclick={()=>finishUnsaved('cancel')}>Cancel</button>
      <button onclick={()=>finishUnsaved('discard')}>Don’t Save</button>
      <button onclick={()=>finishUnsaved('save')}>{unsavedLabels[unsavedAction].save}</button>
    </div>
  </dialog>
  <dialog bind:this={openingModeDialog} aria-labelledby="opening-mode-title" oncancel={event=>{event.preventDefault();finishOpeningModePrompt(false);}}>
    <h2 id="opening-mode-title">How should projects open?</h2>
    <p>You can switch modes at any time with <kbd>E</kbd>.</p>
    <form onsubmit={event=>{event.preventDefault();finishOpeningModePrompt(true);}}>
      <label>Open projects in
        <select bind:value={draftOpeningMode}>
          <option value="read">Read mode</option>
          <option value="edit">Edit mode</option>
        </select>
      </label>
      <div class="dialog-actions">
        <button type="button" onclick={()=>finishOpeningModePrompt(false)}>Close</button>
        <button type="submit">Apply</button>
      </div>
    </form>
  </dialog>
  <dialog class="settings" bind:this={settings}>
    {@render closePanel(()=>settings.close())}<h2>Settings</h2>
    <h3>Startup</h3>
    {#if isTauri()}<label>On startup<select bind:value={startup} onchange={()=>localStorage.setItem('studio-startup',startup)}><option value="welcome">Show welcome screen</option><option value="last">Reopen last project</option></select></label>{/if}
    <label>Open projects in<select value={projectOpeningMode} onchange={event=>setProjectOpeningMode(event.currentTarget.value==='edit'?'edit':'read')}>
      <option value="read">Read mode</option><option value="edit">Edit mode</option>
    </select></label>
    <h3>Appearance</h3>
    <label>Theme<select aria-label="Appearance" bind:value={theme} onchange={()=>localStorage.setItem('studio-theme',theme)}><option>System</option><option>Light</option><option>Dark</option></select></label>
    <label>Online editor presence refresh<select bind:value={presenceSeconds} onchange={e=>localStorage.setItem('tenkivo-presence-seconds',e.currentTarget.value)}>
      {#each [15,30,60] as seconds}<option value={seconds}>{seconds} seconds</option>{/each}
    </select></label>
    <h3>Autosave</h3>
    <label class="check"><input type="checkbox" bind:checked={autosaveEnabled}/> Automatically save changes</label>
    <small>Online projects save to GitHub.</small>
    <label>Interval (minutes)<input type="number" min="1" max="1440" step="1" disabled={!autosaveEnabled} value={autosaveMinutes} onchange={e=>{
      const minutes=e.currentTarget.valueAsNumber;
      if(Number.isInteger(minutes) && minutes>=1 && minutes<=1440)autosaveMinutes=minutes;
      e.currentTarget.value=String(autosaveMinutes);
    }}/></label>
    <h3>Navigation</h3>
    <label>Navigation history limit<input type="number" min="1" max="100" value={historyLimit} onchange={e=>{setLimit(e.currentTarget.valueAsNumber);e.currentTarget.value=String(historyLimit);}}/></label>
    <h3>Canvas Snapping</h3><p>Hold Ctrl while dragging to snap. When moving objects, nearby edges and centers take priority over the grid. Set a step to zero to disable the corresponding increment.</p>
    <div class="snap-fields">
      {#each snapKeys as key}
        <label>{key==='rotate'?'Rotation (degrees)':key==='resize'?'Resize (canvas units)':'Move (canvas units)'}
          <input type="number" min="0" max={key==='rotate'?360:10000} step="any" value={snapping[key]} disabled={!welcome && !editing}
            onchange={e=>setSnap(key,e.currentTarget)}/>
        </label>
      {/each}
    </div>
    {#if welcome}<p>These defaults apply to projects without custom snapping values.</p>{:else if !editing}<p>Enable editing to change this project’s canvas snapping.</p>{/if}
    {#if isTauri()}<p class="app-version">Tenkivo · Version {appVersion}</p>{/if}
  </dialog>
  <dialog bind:this={updateDialog} oncancel={e=>{if(installing)e.preventDefault();}}>
    {#if release}<h2>Update available</h2><p>Current version {release.current} · New version {release.version}</p>
      <p style="white-space:pre-wrap;max-height:40vh;overflow:auto">{release.notes}</p>
      {#if updateError}<p role="alert">{updateError}</p>{/if}
      {#if !release.portable}<p>Automatic replacement is available in the Windows portable build.</p>{/if}
      <div class="dialog-actions">
        <button disabled={installing} onclick={()=>updateDialog.close()}>Later</button>
        {#if release.portable}<button disabled={installing} onclick={applyUpdate}>{installing?'Updating…':androidViewer?'Install update':'Update and restart'}</button>{/if}
      </div>
    {/if}
  </dialog>
  <dialog bind:this={dialog} class:project-transition-dialog={!!projectTransition && dialogType==='Online project' && onlineWorking} class:comments-dialog={dialogType==='Conversations'} class:shortcuts-dialog={dialogType==='Keyboard shortcuts'} oncancel={e=>{if((dialogType==='Online project' && onlineWorking) || (dialogType==='Clean up history' && cleanupWorking))e.preventDefault();}}>
    {#if ['Online project','GitHub account'].includes(dialogType)}
      {@render closePanel(()=>dialog.close(),busy || onlineWorking)}
    {:else if dialogType==='Clean up history'}
      {@render closePanel(()=>dialog.close(),busy || cleanupWorking)}
    {:else if ['Project settings','Keyboard shortcuts','Editor logs','Page history','Conversations'].includes(dialogType)}
      {@render closePanel(()=>dialog.close())}
    {/if}
    <h2>{dialogType==='Online project'?{create:'New Online Project',open:'Open Online Project',save:'Save as Online'}[onlineMode]:(dialogType==='Project settings' || dialogType==='New project') && section?section:dialogType==='New project'?'New Local Project':dialogType}</h2>{#if dialogType==='Conversations' && commentItem}
      {@const thread=commentItem.threads?.find(t=>t.id===threadId)}
      {@const threads=commentItem.threads??[]}
      <section class="comments-panel">
        <strong>{commentItem.name}</strong>
        {#if threads.length>1 || (!thread && threads.length)}
          <label>Thread<select value={threadId} onchange={e=>{const t=commentItem?.threads?.find(t=>t.id===e.currentTarget.value);if(t)viewThread(t);}}>
            {#if !thread}<option value="">New thread</option>{/if}
            {#each threads as t}<option value={t.id}>{t.archived?'Archived · ':''}{t.messages[0].text.slice(0,48)}{unread(t)?' · Unread':''}</option>{/each}
          </select></label>
        {/if}
        {#if thread}
          <div class="comment-list">{#each groupComments(thread.messages) as group (group[0].id)}
            {@const m=group[0]}
            {@const githubId=/^github:(\d+)$/.exec(m.user)?.[1]}
            <article>
            <strong class="comment-author">
              {#if githubId}<span class="page-editor-avatar" aria-hidden="true">{m.author.slice(0,1).toUpperCase()}<img src={'https://avatars.githubusercontent.com/u/'+githubId+'?s=40'} alt="" width="18" height="18" onerror={e=>e.currentTarget.setAttribute('hidden','')}/></span>
              {:else}<span aria-hidden="true">{m.icon??project.users?.find(user=>user.id===m.user)?.icon??'👤'}</span>{/if}
              {m.author}
            </strong> <small>{new Date(m.time).toLocaleString(undefined,{dateStyle:'short',timeStyle:'short'})}</small>{#each group as message (message.id)}<p>{message.text}</p>{/each}</article>{/each}</div>
        {/if}
        {#if editing && editor && !thread?.archived}
          <textarea aria-label="Comment" placeholder={thread?'Write a reply…':'Start a thread…'} bind:value={draftComment} rows="2" onkeydown={e=>{
            if(e.key==='Enter' && (e.ctrlKey || e.metaKey) && !e.isComposing){e.preventDefault();e.stopPropagation();if(!e.repeat)postComment();}
          }}></textarea>
          <button class="send-comment" title="Send (Ctrl / Cmd + Enter)" disabled={!draftComment.trim()} onclick={postComment}>Send</button>
        {:else if !editing}<small>Open edit mode to add comments.</small>{/if}
        {#if thread && (editing || thread.archived)}
          <footer class="thread-actions">
            {#if thread.archived}<button disabled={!editing} onclick={()=>{
              if(!editing)return;
              thread.archived=false;
              change();
            }}>Reopen</button>
            {:else}<button onclick={()=>{thread.archived=true;change();}}>Archive</button>{/if}
            {#if editing}<button onclick={()=>{threadId='';draftComment='';}}>New thread</button>{/if}
          </footer>
        {/if}
      </section>
    {:else if dialogType==='Internal link' && (active || imageSelection.length)}
    <form onsubmit={e=>{e.preventDefault();if(linkType==='web'){const url=webAddress(webTarget);if(url)storeLink({pageId:'',url:url.href});}else storeLink(targetItem?{pageId:targetPage,itemId:targetItem}:{pageId:targetPage});}}>
      <p>{active?(draftRange?'“'+active.body.slice(draftRange.start,draftRange.end)+'”':active.name):imageSelection.length+' images'}</p>
      {#if draftRange}<label>Link to<select bind:value={linkType}><option value="project">Page or object</option><option value="web">Website</option></select></label>{/if}
      {#if linkType==='web'}<label>Web address<input type="url" bind:value={webTarget} placeholder="https://"/></label>{:else}
      <label>Page<select bind:value={targetPage} onchange={()=>targetItem=''}>{#each project.pages as p}<option value={p.id}>{p.name}</option>{/each}</select></label>
      <label>Destination<select bind:value={targetItem}><option value="">Entire page</option>{#each choices as o}{#if targetPage!==current || !imageSelection.includes(o)}<option value={o.id}>{o.name} · {o.kind}</option>{/if}{/each}</select></label>
      {/if}
      <div class="dialog-actions">
        {#if active?(draftRange?active.textLinks?.some(l=>l.start<draftRange!.end && l.end>draftRange!.start):objectLink(active)):imageSelection.some(objectLink)}
          <button type="button" onclick={()=>storeLink()}>Remove link</button>
        {/if}
        <button type="button" onclick={()=>dialog.close()}>Cancel</button>
        <button disabled={linkType==='web'?!webAddress(webTarget):!project.pages.some(p=>p.id===targetPage) || (!!targetItem && !choices.some(o=>o.id===targetItem))}>Apply link</button>
      </div>
    </form>
  {:else if dialogType==='Online project' || dialogType==='GitHub account'}
    {@const managingAccount=dialogType==='GitHub account'}
    {#if account}
      <p>Signed in as <strong>@{account.login}</strong>.</p>
      {#if managingAccount}
        <p>Tenkivo uses this account as your editing identity.</p>
        <div class="dialog-actions"><button disabled={busy} onclick={signOut}>Sign out</button></div>
      {:else}
      {#if onlineMode==='open'}
        {@render discoverableProjects()}
        {#if !discovering && (discoveryError || !discoveredProjects.length)}
          <details class="manual-online-open">
            <summary>Open by repository name…</summary>
            <form onsubmit={e=>{e.preventDefault();void accessOnline('open');}}>
              <label>Repository name<input required placeholder="owner/repository" bind:value={onlineRepo} disabled={busy}/></label>
              <div class="dialog-actions"><button disabled={busy || !onlineRepo.trim()}>Open repository</button></div>
            </form>
          </details>
        {/if}
      {:else}
        {#if onlineMode==='save'}<p>Save this project to a private GitHub repository and continue editing the online copy.</p>{/if}
        <form onsubmit={e=>{e.preventDefault();void accessOnline(onlineMode==='create'?'create':'save');}}>
          <label>Private repository<input required placeholder="owner/repository" bind:value={onlineRepo} disabled={busy}/></label>
          {#if onlineMode==='create'}
            <label>New project name<input required bind:value={onlineNewName} disabled={busy}/></label>
            <details><summary>Tags</summary><fieldset disabled={busy}>{@render tagEditor()}</fieldset></details>
            {#if invalidDraftTags()}<p>Enter a name for each tag.</p>{/if}
          {/if}
          <div class="dialog-actions"><button disabled={busy || !onlineRepo.trim() || (onlineMode==='create' && (!onlineNewName.trim() || invalidDraftTags()))}>{onlineMode==='create'?'Create online project':'Save as Online'}</button></div>
        </form>
      {/if}
      {/if}
    {:else if deviceCode}
      <p>Enter this code on GitHub to connect your account.</p>
      <p class="row" style="justify-content:flex-start"><strong style="user-select:all">{deviceCode}</strong><button type="button" onclick={copySignInCode}>{copiedCode?'Copied':'Copy code'}</button></p>
      <div class="dialog-actions"><button type="button" onclick={()=>void invoke('open_web',{url:'https://github.com/login/device'}).catch(error=>onlineError=String(error))}>Open GitHub sign-in ↗</button></div>
    {:else}
      <form onsubmit={e=>{e.preventDefault();void requestSignIn();}}>
        {#if !configuredClientId}
          <p>Set up a GitHub App with Device Flow, then copy its public Client ID here. GitHub will ask you to sign in in your browser.</p>
          <label>Public Client ID from GitHub App settings
            <input required bind:value={clientId} disabled={onlineWorking} placeholder="GitHub App Client ID" autocomplete="off" spellcheck="false"/>
          </label>
        {/if}
        <div class="dialog-actions">
          {#if !configuredClientId}<button type="button" onclick={()=>void invoke('open_web',{url:'https://github.com/settings/apps'}).catch(error=>onlineError=String(error))}>Open GitHub App settings ↗</button>{/if}
          <button disabled={onlineWorking || !(configuredClientId || clientId.trim())}>Sign in with GitHub</button>
        </div>
      </form>
    {/if}
    {#if onlineError}<p role="alert">{onlineError}</p>{/if}
    {#if deviceCode}
      <div class="dialog-actions online-dialog-footer">
        <button onclick={signOut}>Cancel sign-in</button>
      </div>
    {/if}
  {:else if dialogType==='Save failed'}
    <p>Your changes are still open. You can retry the save or keep editing.</p>
    <p>{saveError}</p>
    <div class="dialog-actions">
      {#if onlineProject}<button onclick={()=>{dialog.close();void saveAsLocal(true);}}>Save a Local Copy…</button>{/if}
      <button onclick={()=>{dialog.close();void saveFile();}}>Retry</button>
      <button onclick={()=>dialog.close()}>Keep Editing</button>
    </div>
  {:else if dialogType==='Online save conflict'}
    <p>Someone saved a newer version on GitHub. Your changes are still open. Save a local recovery copy before reloading, or discard them to open the latest version.</p>
    <div class="dialog-actions">
      <button onclick={()=>{dialog.close();void saveAsLocal(true);}}>Save a Local Copy…</button>
      <button onclick={()=>{dialog.close();void accessOnline('reload');}}>Discard Changes and Reload…</button>
      <button onclick={()=>dialog.close()}>Keep Editing</button>
    </div>
  {:else if dialogType==='GitHub users' && onlineProject}
    <GitHubProjectUsers repo={onlineProject.repo} onback={()=>{dialogType='Project settings';}}/>
  {:else if dialogType==='Project settings' || dialogType==='New project'}
    {@const creating=dialogType==='New project'}
    <form class="project-form" onsubmit={e=>{e.preventDefault();if(section)leaveSection(true);else if(creating)void named();else applyOptions();}}>
      {#if !section}<fieldset disabled={!creating && !editing}><label>Project name<input required bind:value={draftName}/></label>
      <label>Description<textarea bind:value={draftDescription}></textarea></label>
      </fieldset>
      <button class="add-project-entry" type="button" onclick={()=>openSection('Tags')}>Tags　›</button>
      {#if onlineProject}<button class="add-project-entry" type="button" disabled={!account} onclick={()=>{dialogType='GitHub users';}}>Users on GitHub　›</button>
      {:else}<button class="add-project-entry" type="button" onclick={()=>openSection('Users')}>Local profiles　›</button>{/if}
      {#if !creating}<button class="add-project-entry" type="button" disabled={!editing || !canSaveProject} onclick={()=>openCleanup()}>Clean up history…</button>{/if}
      {#if !creating && onlineProject}
        <section class="project-cache" aria-label="Project cache">
          <h3>Project cache</h3>
          <p>Downloaded files are kept on this device so they open faster.</p>
          <div class="row">
            <button type="button" disabled={projectCacheBusy} onclick={()=>manageProjectCache('open')}>Open cache folder</button>
            <button type="button" disabled={projectCacheBusy} onclick={()=>manageProjectCache('clear')}>Clear cache…</button>
          </div>
          {#if projectCacheStatus}<p role="status">{projectCacheStatus}</p>{/if}
          {#if projectCacheError}<p role="alert">{projectCacheError}</p>{/if}
        </section>
      {/if}
      {:else if section==='Tags'}<fieldset disabled={!creating && !editing}>
      {@render tagEditor()}
      </fieldset>{:else}<fieldset disabled={!creating && !editing}>
      {#each draftUsers as u (u.id)}
        <div class="department-editor"><select aria-label={'Icon for '+u.name} bind:value={u.icon}>{#each userIcons as icon}<option value={icon}>{icon}</option>{/each}</select>
        <input required aria-label="User name" placeholder="User name" bind:value={u.name}/>
        <button type="button" disabled={u.id===editorId && !creating} aria-label={'Remove user '+u.name} onclick={()=>draftUsers=draftUsers.filter(v=>v.id!==u.id)}>×</button></div>
      {/each}
      <button class="add-project-entry" type="button" onclick={()=>draftUsers.push({id:crypto.randomUUID(),name:'',icon:userIcons[0]})}>Add New User</button>
      {#if !validUsers && draftUsers.every(u=>u.name.trim())}<p role="alert">Choose a distinct name for each user.</p>{/if}
      </fieldset>{/if}
      {#if !creating && !editing}<p>Read mode is on. Enable editing to change project settings.</p>{/if}
      {#if creating && !section && creationError}<p role="alert">{creationError}</p>{/if}
      <div class="dialog-actions settings-footer">
        {#if creating && !section}<button type="button" onclick={()=>dialog.close()}>Cancel</button>{/if}
        <button disabled={busy || !validUsers || (!creating && !editing) || ((!section || !creating) && !draftName.trim()) || invalidDraftTags()}>{creating && !section?'Create':'Apply changes'}</button>
        {#if section}<button class="settings-back" type="button" onclick={()=>leaveSection(false)}>Back</button>{/if}
      </div>
    </form>
  {:else if dialogType==='Select editing user'}
    <form class="user-picker" onsubmit={e=>{e.preventDefault();enterEditing();}}>
      {#if registering}
        <label>User name<input required bind:value={userName}/></label>
        <label>Icon<select bind:value={userIcon}>{#each userIcons as icon}<option value={icon}>{icon}</option>{/each}</select></label>
        {#if userName.trim() && !validRegistration}<p role="alert">This user name is already in use.</p>{/if}
        {#if pickerUsers.length}<button type="button" onclick={()=>registering=false}>Choose existing user</button>{/if}
      {:else}
        <label>User<select bind:value={selectedUser} onkeydown={confirmSelectedUser}>{#each pickerUsers as u}<option value={u.id}>{u.icon} {u.id===onlineIdentity?.id?'@'+u.name+' (GitHub)':u.name}</option>{/each}</select></label>
        <button type="button" onclick={()=>registering=true}>Add New User</button>
      {/if}
      <div class="dialog-actions"><button type="button" onclick={()=>dialog.close()}>Cancel</button><button disabled={registering?!validRegistration:!selectedUser}>Start editing</button></div>
    </form>
  {:else if dialogType==='Clean up history'}
    <p>{cleanupPage ? historyPage?.name : project.name} · {cleanupPage?'This page':'All pages'}</p>
    {#if dirty || (!onlineProject && !path)}
      <p>Save the project to preview history cleanup.</p>
      <button disabled={busy} onclick={async()=>{await saveFile();if(!dirty && (onlineProject || path))await previewCleanup();}}>Save and preview</button>
    {:else}
      <label>Versions to keep<select value={cleanupKeep} disabled={cleanupWorking} onchange={e=>{cleanupKeep=Number(e.currentTarget.value);void previewCleanup();}}>
        <option value={10}>Latest 10 saved versions per page</option><option value={0}>Current state only</option>
      </select></label>
      {#if cleanupPreview}
        <p>{cleanupIds.length} saved versions to remove · {cleanupPreview.files.length} unreferenced files</p>
        {#if cleanupPreview.files.length}
          <details><summary>Files · {((cleanupPreview.files.reduce((sum,f)=>sum+(f.bytes??0),0))/1048576).toFixed(2)} MiB{cleanupPreview.files.some(f=>f.bytes===null)?' + unknown sizes':''}</summary>
            <ul>{#each cleanupPreview.files as file}<li>{file.name} · {file.bytes===null?'Size unavailable':file.bytes.toLocaleString()+' bytes'}</li>{/each}</ul>
          </details>
        {/if}
        <p>Current pages and trash are preserved. Removed versions cannot be restored in Tenkivo.</p>
        {#if onlineProject}<p>Earlier Git commits retain their files.</p>{/if}
      {/if}
    {/if}
    {#if cleanupError}<p role="alert">{cleanupError}</p>{/if}
    <div class="dialog-actions">
      <button disabled={dirty || busy || cleanupWorking || !cleanupIds.length || !cleanupPreview} onclick={confirmCleanup}>Remove versions and unused files</button></div>
  {:else if dialogType==='Page history' && historyPage}
    {@const preview=chosenVersion?.page??historyPage}
    <div class="page-history">
      <nav aria-label="Page versions">
        <button class="history-cleanup" disabled={!editing || !canSaveProject} onclick={()=>openCleanup(historyPageId)}>Clean up history…</button>
        <button class:chosen={!chosenVersion} aria-pressed={!chosenVersion} onclick={()=>chosenVersionId=''}>Current state</button>
        {#each pageVersions as v (v.id)}
          <button class:chosen={v.id===chosenVersionId} aria-pressed={v.id===chosenVersionId} onclick={()=>chosenVersionId=v.id}>
            <strong>{v.restoredFrom?'Restored version':v.date?'Saved version':'Initial snapshot'}</strong>
            <span>{v.author?v.author.icon+' '+v.author.name:'Unknown author'}</span>
            {#if v.date}<time datetime={v.date}>{new Date(v.date).toLocaleString()}</time>{:else}<small>Original date unavailable</small>{/if}
          </button>
        {:else}<p>Saved versions appear here after saving.</p>{/each}
      </nav>
      <section aria-label="Version preview">
        <h3>{preview.name}</h3>
        <p>{preview.items.length} objects</p>
        <VersionChanges page={preview} versions={pageVersions} selected={chosenVersion}/>
        <ul>{#each preview.items as object}<li><strong>{object.name}</strong><small>{object.kind}</small>{#if object.kind==='Note' && object.body}<div>{object.body}</div>{/if}</li>{/each}</ul>
        {#if chosenVersion}
          {#if !editing}<p>Enable editing to restore a version.</p>
          {:else}<p>Restoring creates a new version and keeps the current state in history. Save to keep the change.</p>{/if}
          <button disabled={!editing || busy} onclick={restorePageVersion}>Restore as new version</button>
        {/if}
      </section>
    </div>
  {:else if dialogType==='Set as page image'}
    <form onsubmit={e=>{
      e.preventDefault();
      const page=project.pages.find(p=>p.id===linkPage);
      if(page && coverSource && editing)void setPageImage(page,coverSource);
      coverSource=undefined;dialog.close();
    }}>
      <label>Page<select bind:value={linkPage}>{#each treeRows(project.pages) as row}<option value={row.p.id}>{row.p.name}</option>{/each}</select></label>
      <div class="dialog-actions"><button type="button" onclick={()=>dialog.close()}>Cancel</button><button disabled={!editing}>Set image</button></div>
    </form>
  {:else if dialogType==='Add page link'}
    <form onsubmit={e=>{e.preventDefault();const p=project.pages.find(v=>v.id===linkPage);if(p)addPageLink(p,insertAt);dialog.close();}}>
      <label>Page<select bind:value={linkPage}>{#each project.pages as p}<option value={p.id}>{p.name}</option>{/each}</select></label><div class="dialog-actions"><button type="button" onclick={()=>dialog.close()}>Cancel</button><button>Add link</button></div></form>
  {:else if dialogType==='Image placeholder'}
    <form onsubmit={event=>{event.preventDefault();void createImagePlaceholder();}}>
      <label>Text (optional)<textarea bind:value={placeholderText} rows="3" maxlength="240" disabled={placeholderWorking}></textarea></label>
      <label>Size preset<select value={placeholderPresets.some(([w,h])=>w===placeholderWidth && h===placeholderHeight)?placeholderWidth+'x'+placeholderHeight:''}
        disabled={placeholderWorking} onchange={event=>{
          if(!event.currentTarget.value)return;
          [placeholderWidth,placeholderHeight]=event.currentTarget.value.split('x').map(Number);
        }}>
        <option value="">Custom</option>
        {#each placeholderPresets as [w,h]}<option value={w+'x'+h}>{w} × {h}</option>{/each}
      </select></label>
      <div class="placeholder-dimensions">
        <label>Width (px)<input type="number" min="1" max="4096" step="1" required bind:value={placeholderWidth} disabled={placeholderWorking}/></label>
        <label>Height (px)<input type="number" min="1" max="4096" step="1" required bind:value={placeholderHeight} disabled={placeholderWorking}/></label>
      </div>
      {#if placeholderError}<p role="alert">{placeholderError}</p>{/if}
      <div class="dialog-actions">
        <button type="button" disabled={placeholderWorking} onclick={()=>dialog.close()}>Cancel</button>
        <button disabled={placeholderWorking || !validTextureSize(placeholderWidth) || !validTextureSize(placeholderHeight)}>{placeholderWorking?'Creating…':'Create image'}</button>
      </div>
    </form>
  {:else if dialogType==='Add web link'}
    <form onsubmit={e=>{e.preventDefault();if(insertUrl(linkUrl,insertAt?.x,insertAt?.y))dialog.close();}}><label>URL<input type="url" required bind:value={linkUrl}/></label><div class="dialog-actions"><button type="button" onclick={()=>dialog.close()}>Cancel</button><button disabled={!webAddress(linkUrl)}>Add link</button></div></form>
  {:else if dialogType==='Editor logs'}
    <div class="log-list">{#each [...diagnostics.entries].reverse() as entry}<article><time>{new Date(entry.time).toLocaleString()}</time><strong>{entry.level.toUpperCase()} · {entry.context}</strong><pre>{entry.message}</pre></article>{:else}<p>No activity recorded in this session.</p>{/each}</div>
  {:else if dialogType==='Empty trash'}<p>Remove {project.trash?.length} {project.trash?.length===1?'page':'pages'} from this project’s trash?</p>
    <div class="dialog-actions"><button onclick={()=>dialog.close()}>Cancel</button><button onclick={emptyTrash}>Empty trash</button></div>
  {:else if dialogType==='Rename page' || dialogType==='Rename folder'}
    <form onsubmit={e=>{e.preventDefault();applyPageName();}}>
      <label>Name<input class="rename-page-input" required bind:value={name}/></label>
      <div class="dialog-actions"><button type="button" onclick={()=>dialog.close()}>Cancel</button><button disabled={!name.trim()}>Rename</button></div>
    </form>
  {:else if dialogType==='Delete page' && pendingPage}<p>Move “{pendingPage.name}” to the trash? Its child pages will move up one level.</p><div class="dialog-actions"><button onclick={()=>dialog.close()}>Cancel</button><button onclick={deletePage}>Move to trash</button></div>
  {:else if dialogType==='Keyboard shortcuts'}
    <KeyboardShortcuts/>
  {:else}<form onsubmit={e=>{e.preventDefault();void named();}}>
    <label>Name<input required bind:value={name}/></label>
    {#if dialogType==='New page'}<label class="check"><input type="checkbox" bind:checked={createAsFolder}/> Create as folder</label>{/if}
    <div class="dialog-actions"><button type="button" onclick={()=>dialog.close()}>Cancel</button><button disabled={!name.trim()}>Create</button></div>
  </form>{/if}</dialog>
  <input hidden bind:this={imageInput} type="file" accept="image/png,image/jpeg,image/gif,image/webp" multiple onchange={e=>{void importImages([...(e.currentTarget.files??[])],insertAt?.x,insertAt?.y);e.currentTarget.value='';}}/>
  <input hidden bind:this={pageImageInput} type="file" accept="image/png,image/jpeg,image/gif,image/webp" onchange={event=>{
    const file=event.currentTarget.files?.[0], page=pageImageTarget;
    event.currentTarget.value='';pageImageTarget=undefined;
    if(file && page)void setPageImage(page,file);
  }}/>
  <input hidden bind:this={fileInput} type="file" accept=".tkv" onchange={async e=>{const f=e.currentTarget.files?.[0];e.currentTarget.value='';if(f)try{if(!/\.tkv$/i.test(f.name))throw Error('Choose a Tenkivo project file (.tkv).');if(await confirmUnsaved('open'))await openProjectWithProgress(()=>f.text(),'');}catch(err){recordError('Open file',err);status=String(err);if(welcome)welcomeError=status;}}}/>
</div>
<ExportDialog {theme} repo={onlineProject?.repo} bind:this={exporter} {project} {path} {filters} {pageTags} convert={convertExternal} ensureSaved={ensureExportSaved} archiveDocument={async()=>JSON.stringify(await compactSaveDocument(shareSnapshot(project),path))} notify={exportNotice}/>
