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
      const request=indexedDB.open('tenkivo-recovery',2);
      request.onupgradeneeded=()=>{
        request.result.createObjectStore('geometry',{keyPath:['projectKey','session','pageId','id']}).createIndex('project','projectKey');
        if(!request.result.objectStoreNames.contains('drafts'))request.result.createObjectStore('drafts',{keyPath:['projectKey','session']})
          .createIndex('project','projectKey');
      };
      request.onsuccess=()=>resolve(request.result);
      request.onerror=()=>{connection=undefined;reject(request.error);};
    });
  }
  return connection;
}
export async function draftsFor(key:string):Promise<RecoveryDraft[]>{
  const db=await database();
  return new Promise((resolve,reject)=>{
    const tx=db.transaction(['drafts','geometry']);
    const read=tx.objectStore('drafts').index('project').getAll(key);
    const patches=tx.objectStore('geometry').index('project').getAll(key);
    tx.onabort=()=>reject(tx.error);
    tx.oncomplete=()=>{
      try{
        const drafts=read.result as RecoveryDraft[];
        for(const draft of drafts){
          const rows=patches.result.filter(row=>row.session===draft.session);
          if(!rows.length)continue;
          const doc:Project=JSON.parse(draft.document);
          const pages=new Map(doc.pages.map(p=>[p.id,new Map(p.items.map(o=>[o.id,o]))]));
          for(const row of rows){
            const item=pages.get(row.pageId)?.get(row.id);
            if(!item)throw Error('Recovery object missing.');
            Object.assign(item,row.geometry);
            if(row.updated>=draft.updated)Object.assign(draft,{updated:row.updated,page:row.page,sha:row.sha});
          }
          draft.document=JSON.stringify(doc);
        }
        resolve(drafts.sort((a,b)=>b.updated-a.updated));
      }catch(error){reject(error);}
    };
  });
}
export async function persistDraft(header:DraftHeader,document:Project|undefined,changes:Changes){
  const db=await database();
  const raw=document && JSON.stringify(document);
  const tx=db.transaction(['drafts','geometry'],'readwrite',{durability:'strict'});
  const geometry=tx.objectStore('geometry');
  if(raw){
    tx.objectStore('drafts').put({...header,document:raw});
    geometry.delete(sessionRange(header.projectKey,header.session));
  }else{
    for(const {pageId,items} of changes)for(const item of items)
      geometry.put({...header,pageId,id:item.id,geometry:item});
  }
  await completed(tx);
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
export async function removeDraft(key:string,session:string){
  const db=await database();
  const tx=db.transaction(['drafts','geometry'],'readwrite');
  tx.objectStore('drafts').delete([key,session]);
  tx.objectStore('geometry').delete(sessionRange(key,session));
  await completed(tx);
}
