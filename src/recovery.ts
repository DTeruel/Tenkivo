import type {Item, Project} from './model';
export type Geometry=Pick<Item,'id'|'x'|'y'|'w'|'h'|'rotation'|'parent'>;
export type Changes={pageId:string;items:Geometry[]}[];
export type DraftHeader=Omit<RecoveryDraft,'document'>;

export interface RecoveryDraft {
  projectKey:string;
  session:string;
  updated:number;
  page:string;
  sha?:string;
  document:string;
}

let connection:Promise<IDBDatabase>|undefined;
function database(){
  if(!connection){
    connection=new Promise<IDBDatabase>((resolve,reject)=>{
      const request=indexedDB.open('tenkivo-recovery',3);
      request.onupgradeneeded=()=>{
        const db=request.result;
        if(!db.objectStoreNames.contains('geometry'))
          db.createObjectStore('geometry',{keyPath:['projectKey','session','pageId','id']}).createIndex('project','projectKey');
        const drafts=db.objectStoreNames.contains('drafts')
          ? request.transaction!.objectStore('drafts')
          : db.createObjectStore('drafts',{keyPath:['projectKey','session']});
        const headers=db.createObjectStore('headers',{keyPath:['projectKey','session']});
        headers.createIndex('project','projectKey');
        const scan=drafts.openCursor();
        scan.onsuccess=()=>{
          const cursor=scan.result;
          if(!cursor)return;
          const {document:_,...header}=cursor.value as RecoveryDraft;
          headers.put(header);
          cursor.continue();
        };
      };
      request.onsuccess=()=>resolve(request.result);
      request.onerror=()=>{connection=undefined;reject(request.error);};
    });
  }
  return connection;
}
export async function draftsFor(key:string):Promise<DraftHeader[]>{
  const db=await database();
  const tx=db.transaction(['headers','geometry']);
  const headers=tx.objectStore('headers').index('project').getAll(key);
  const patches=tx.objectStore('geometry').index('project').getAll(key);
  await completed(tx);
  const drafts=new Map<string,DraftHeader>(headers.result.map(header=>[header.session,header]));
  for(const row of patches.result){
    const draft=drafts.get(row.session);
    if(draft && row.updated>=draft.updated)Object.assign(draft,{updated:row.updated,page:row.page,sha:row.sha});
  }
  return [...drafts.values()].sort((a,b)=>b.updated-a.updated);
}
export async function readDraft(header:DraftHeader):Promise<Project>{
  const db=await database();
  const tx=db.transaction(['drafts','geometry']);
  const read=tx.objectStore('drafts').get([header.projectKey,header.session]);
  const patches=tx.objectStore('geometry').getAll(sessionRange(header.projectKey,header.session));
  await completed(tx);
  if(!read.result)throw Error('Recovery draft is unavailable.');
  const record=read.result;
  if(record.images)for(let i=0;i<record.images.length;i++){
    if(record.images[i] instanceof Blob)record.images[i]=await record.images[i].text();
  }
  const doc=decodeDocument(record);
  if(patches.result.length){
    const pages=new Map(doc.pages.map(p=>[p.id,new Map(p.items.map(o=>[o.id,o]))]));
    for(const row of patches.result){
      const item=pages.get(row.pageId)?.get(row.id);
      if(!item)throw Error('Recovery object missing.');
      Object.assign(item,row.geometry);
    }
  }
  return doc;
}
export async function persistDraft(header:DraftHeader,document:ReturnType<typeof packDraft>|undefined,changes:Changes){
  const db=await database();
  const packed=document && {document:JSON.stringify(document.doc),images:document.images};
  const tx=db.transaction(['drafts','geometry','headers'],'readwrite',{durability:'strict'});
  const geometry=tx.objectStore('geometry');
  if(packed){
    tx.objectStore('headers').put(header);
    tx.objectStore('drafts').put({...header,...packed});
    geometry.delete(sessionRange(header.projectKey,header.session));
  }else{
    for(const {pageId,items} of changes)for(const item of items)
      geometry.put({...header,pageId,id:item.id,geometry:item});
  }
  await completed(tx);
}
// Revisions may contain the same embedded image many times. Keep it once in the draft.
// Blob handles cross the worker boundary without copying the original strings.
export function packDraft(project:Project,cache:Map<string,Blob>){
  const ids=new Map<string,number>();
  const images:Blob[]=[];
  function ref(value?:string){
    if(!value?.startsWith('data:image/'))return value;
    let id=ids.get(value);
    if(id===undefined){
      id=images.length;
      ids.set(value,id);
      const blob=cache.get(value)??new Blob([value]);
      cache.set(value,blob);
      images.push(blob);
    }
    return id;
  }
  function page(p:Project['pages'][number]){
    return {...p,coverImage:ref(p.coverImage),items:p.items.map(o=>({...o,source:ref(o.source)}))};
  }
  const doc={...project,pages:project.pages.map(page),trash:project.trash?.map(page),
    pageHistory:project.pageHistory?.map(v=>({...v,page:page(v.page)}))};
  for(const key of cache.keys())if(!ids.has(key))cache.delete(key);
  return {doc,images};
}
function decodeDocument(draft:RecoveryDraft & {images?:string[]}):Project{
  return JSON.parse(draft.document,(key,value)=>{
    if(!draft.images || (key!=='source' && key!=='coverImage') || typeof value!=='number')return value;
    const source=draft.images[value];
    if(source===undefined)throw Error('Recovery image missing.');
    return source;
  });
}
function sessionRange(key:string,session:string){
  return IDBKeyRange.bound([key,session],[key,session,[]]);
}
function completed(tx:IDBTransaction){
  return new Promise<void>((resolve,reject)=>{
    tx.oncomplete=()=>resolve();
    tx.onabort=()=>reject(tx.error??Error('Recovery transaction aborted.'));
  });
}
export function removeDraft(key:string,session:string){
  return removeDrafts(key,[session]);
}

export async function removeDrafts(key:string,sessions:string[]){
  const db=await database();
  const tx=db.transaction(['drafts','geometry','headers'],'readwrite');
  for(const session of sessions){
    tx.objectStore('headers').delete([key,session]);
    tx.objectStore('drafts').delete([key,session]);
    tx.objectStore('geometry').delete(sessionRange(key,session));
  }
  await completed(tx);
}
