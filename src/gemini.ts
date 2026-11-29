const endpoint='https://generativelanguage.googleapis.com/v1beta/';
export type Message={role:'user'|'model';text:string};
type Credential={key:CryptoKey;iv:Uint8Array<ArrayBuffer>;value:ArrayBuffer};

async function account(action:'read'|'write'|'clear',credential?:Credential,provider='studio'):Promise<Credential|undefined>{
  const db=await new Promise<IDBDatabase>((resolve,reject)=>{
    const request=indexedDB.open('tenkivo-ai',1);
    request.onupgradeneeded=()=>request.result.createObjectStore('account');
    request.onsuccess=()=>resolve(request.result);
    request.onerror=()=>reject(request.error);
  });
  try{
    return await new Promise<Credential|undefined>((resolve,reject)=>{
      const tx=db.transaction('account',action==='read'?'readonly':'readwrite');
      const store=tx.objectStore('account');
      const request=action==='read'?store.get(provider):action==='clear'?store.delete(provider):store.put(credential,provider);
      tx.oncomplete=()=>resolve(action==='read'?request.result:undefined);
      tx.onabort=()=>reject(tx.error??new Error('Could not access the saved connection.'));
    });
  }finally{db.close();}
}
export async function savedKey(provider='studio'){
  const entry=await account('read',undefined,provider);
  return entry?new TextDecoder().decode(await crypto.subtle.decrypt({name:'AES-GCM',iv:entry.iv},entry.key,entry.value)):'';
}
export async function rememberKey(secret:string,provider='studio'){
  const key=await crypto.subtle.generateKey({name:'AES-GCM',length:256},false,['encrypt','decrypt']);
  const iv=crypto.getRandomValues(new Uint8Array(12));
  const value=await crypto.subtle.encrypt({name:'AES-GCM',iv},key,new TextEncoder().encode(secret));
  await account('write',{key,iv,value},provider);
}
export const disconnect=(provider='studio')=>account('clear',undefined,provider);
export class ModelUnavailable extends Error {
  constructor(public label:string,public until:number){super(label);}
}
async function request(path:string,key:string,signal:AbortSignal,body?:unknown){
  const response=await fetch(endpoint+path,{method:body?'POST':'GET',headers:{'x-goog-api-key':key,...(body?{'Content-Type':'application/json'}:{})},
    body:body?JSON.stringify(body):undefined,signal,redirect:'error',credentials:'omit'});
  if(!response.ok){
    if(path.includes(':') && response.status===404)
      throw new ModelUnavailable('Unavailable',Date.now()+24*60*60*1000);
    if(path.includes(':') && response.status===429){
      const data=await response.json().catch(()=>null);
      const delay=data?.error?.details?.find((d:{retryDelay?:string})=>d.retryDelay)?.retryDelay;
      const seconds=Number.parseFloat(delay);
      throw new ModelUnavailable('Rate limited',Date.now()+1000*(seconds>0?Math.ceil(seconds):60));
    }
    if(path.includes(':') && response.status===403){
      const data=await response.json().catch(()=>null);
      if(/(?:access to (?:this |the )?model|permission to (?:use|access) (?:this |the )?model)/i.test(data?.error?.message??''))
        throw new ModelUnavailable('No model access',Date.now()+60*60*1000);
    }
    if(response.status===429)throw Error('Free quota reached. Try another model or try again later.');
    if([400,401,403].includes(response.status))throw Error('Google rejected this request. Check the API key and model access in AI Studio.');
    throw Error('Google AI Studio returned HTTP '+response.status+'. Try again later.');
  }
  return response.json();
}
export function checkModel(key:string,id:string,signal:AbortSignal){
  return request(id+':countTokens',key,signal,{contents:[{parts:[{text:'Hi'}]}]});
}
export async function listModels(key:string,signal:AbortSignal){
  const models:{id:string;name:string;canCount:boolean}[]=[];
  let token='';
  do{
    const page=await request('models?pageSize=1000&pageToken='+encodeURIComponent(token),key,signal);
    for(const model of page.models??[]){
      // models.list describes capabilities, not the account's billing tier.
      // Restrict the picker to text models offered with free-tier inference.
      if(/^models\/gemini-(?:2\.5-(?:pro|flash|flash-lite)|3-flash-preview|3\.1-flash-lite(?:-preview)?|3\.5-flash(?:-lite)?|3\.8-flash)$/.test(model.name) && model.supportedGenerationMethods?.includes('generateContent'))
        models.push({id:model.name,name:model.displayName??model.name.slice(7),canCount:model.supportedGenerationMethods.includes('countTokens')});
    }
    token=page.nextPageToken??'';
  }while(token);
  const tier=(id:string)=>id.endsWith('-pro')?0:id.includes('-lite')?2:1;
  return models.sort((a,b)=>tier(a.id)-tier(b.id)||b.id.localeCompare(a.id,'en',{numeric:true}));
}
export async function reply(key:string,model:string,messages:Message[],signal:AbortSignal){
  const data=await request(model+':generateContent',key,signal,{contents:messages.map(m=>({role:m.role,parts:[{text:m.text}]}))});
  const parts:{text?:string;thought?:boolean}[]=data.candidates?.[0]?.content?.parts??[];
  const answer=parts.filter(p=>!p.thought).map(p=>p.text??'').join('');
  if(!answer.trim())throw Error('Google returned no text. Try rephrasing your message.');
  return answer;
}
