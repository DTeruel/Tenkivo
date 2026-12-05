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
      const request=indexedDB.open('tenkivo-recovery',1);
      request.onupgradeneeded=()=>{
        request.result.createObjectStore('drafts',{keyPath:['projectKey','session']})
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
    const read=db.transaction('drafts').objectStore('drafts').index('project').getAll(key);
    read.onsuccess=()=>resolve((read.result as RecoveryDraft[]).sort((a,b)=>b.updated-a.updated));
    read.onerror=()=>reject(read.error);
  });
}
export async function writeDraft(draft:RecoveryDraft){
  await update(store=>store.put(draft));
}
export async function removeDraft(key:string,session:string){
  await update(store=>store.delete([key,session]));
}
async function update(action:(store:IDBObjectStore)=>void){
  const db=await database();
  await new Promise<void>((resolve,reject)=>{
    const tx=db.transaction('drafts','readwrite',{durability:'strict'});
    tx.oncomplete=()=>resolve();
    tx.onabort=()=>reject(tx.error??Error('Recovery storage transaction aborted.'));
    action(tx.objectStore('drafts'));
  });
}
