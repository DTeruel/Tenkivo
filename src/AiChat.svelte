<script lang="ts">
  import {onMount,tick} from 'svelte';
  import {savedKey,rememberKey,disconnect,listModels,reply,checkModel,ModelUnavailable,type Message} from './gemini';
  import {invoke,recordError} from './diagnostics.svelte';
  let {identity}:{identity:string}=$props();
  const controller=new AbortController();
  let secret=$state(''),entry=$state(''),draft=$state(''),model=$state(''),error=$state(''),busy=$state(true);
  let messages=$state<Message[]>([]),models=$state<{id:string;name:string}[]>([]);
  let end:HTMLElement;
  type Block={label:string;until:number};
  let blocked=$state<Record<string,Block>>({}),cacheKey='';
  function block(id:string,e:ModelUnavailable){
    blocked={...blocked,[id]:{label:e.label,until:e.until}};
    localStorage.setItem(cacheKey,JSON.stringify(blocked));
  }
  function selectAvailable(){
    if(models.some(m=>m.id===model && !blocked[m.id]))return;
    model=models.find(m=>!blocked[m.id])?.id??'';
  }
  function expire(){
    for(const [id,reason] of Object.entries(blocked))if(reason.until<=Date.now())delete blocked[id];
    selectAvailable();
  }
  const storage=()=> 'tenkivo-ai-chat:'+identity;
  function fail(e:unknown){if(!controller.signal.aborted){error=String(e);recordError('AI Chat',error);}}
  async function refresh(key:string){
    const choices=await listModels(key,controller.signal);
    models=choices;
    const digest=new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode(key)));
    cacheKey='tenkivo-ai-availability:'+Array.from(digest,b=>b.toString(16).padStart(2,'0')).join('');
    blocked=JSON.parse(localStorage.getItem(cacheKey)??'{}');
    expire();
    if(!choices.length)throw Error('No compatible Gemini chat models were found.');
    await Promise.all(choices.filter(m=>m.canCount && !blocked[m.id]).map(async m=>{
      try{await checkModel(key,m.id,controller.signal);}
      catch(e){
        if(controller.signal.aborted)return;
        if(e instanceof ModelUnavailable && e.label!=='Rate limited')block(m.id,e);
        else recordError('AI Chat model check ('+m.name+')',e);
      }
    }));
    selectAvailable();
  }
  onMount(()=>{
    void (async()=>{
      try{
        const chat=JSON.parse(localStorage.getItem(storage())??'{}');
        messages=chat.messages??[];model=chat.model??'';
        secret=await savedKey();if(secret)await refresh(secret);
      }catch(e){fail(e);}finally{busy=false;await scroll();}
    })();
    const timer=setInterval(()=>{if(!busy)expire();},1000);
    return ()=>{clearInterval(timer);controller.abort();};
  });
  async function scroll(){await tick();end?.scrollIntoView({block:'nearest'});}
  async function connect(){
    busy=true;error='';
    try{const key=entry.trim()||secret;await refresh(key);if(entry.trim()){await rememberKey(key);secret=key;entry='';}}
    catch(e){fail(e);}finally{busy=false;}
  }
  async function logout(){
    try{await disconnect();secret='';entry='';models=[];error='';}catch(e){fail(e);}
  }
  async function send(){
    if(busy||!model||!draft.trim())return;
    const outgoing:Message[]=[...messages,{role:'user',text:draft.trim()}];
    busy=true;error='';
    try{
      const text=await reply(secret,model,outgoing,controller.signal);
      if(controller.signal.aborted)return;
      messages=[...outgoing,{role:'model',text}];draft='';
      localStorage.setItem(storage(),JSON.stringify({model,messages}));await scroll();
    }catch(e){
      if(e instanceof ModelUnavailable && !controller.signal.aborted){
        const failed=model;
        block(failed,e);
        const index=models.findIndex(m=>m.id===failed);
        model=[...models.slice(index+1),...models.slice(0,index)].find(m=>!blocked[m.id])?.id??'';
        fail(new Error(e.label+'. '+(model?'Another model is selected. Send again to use it.':'No models are available right now.')));
      }else fail(e);
    }finally{busy=false;}
  }
</script>

{#if !secret}
  <p>Connect a key from a free-tier Google AI Studio project. A project with billing enabled may incur charges.</p>
  <button onclick={()=>invoke('open_web',{url:'https://aistudio.google.com/apikey'}).catch(fail)}>Open Google AI Studio ↗</button>
  <label>API key<input type="password" autocomplete="off" bind:value={entry}/></label>
  <button disabled={busy||!entry.trim()} onclick={connect}>Connect</button>
{:else}
  <label>Gemini model<select disabled={busy} bind:value={model}>
    {#if !model}<option value="">No model available</option>{/if}
    {#each models as m}<option value={m.id} disabled={!!blocked[m.id]}>{m.name}{blocked[m.id]?' · '+blocked[m.id].label:''}</option>{/each}
  </select></label>
  <button onclick={()=>invoke('open_web',{url:'https://aistudio.google.com/rate-limit'}).catch(fail)}>View usage and limits ↗</button>
  <div class="actions"><button disabled={busy} onclick={connect}>Refresh models</button><button disabled={busy} onclick={logout}>Disconnect</button></div>
{/if}
{#if error}<p role="alert">{error}</p>{/if}
<div class="conversation" role="log">
  {#each messages as message}<article><strong>{message.role==='user'?'You':'Gemini'}</strong><div>{message.text}</div></article>{/each}
  <span bind:this={end}></span>
</div>
{#if secret}
  <label>Message<textarea rows="3" placeholder="Ask Gemini…" bind:value={draft} disabled={busy}
    onkeydown={e=>{if(e.key==='Enter'&&(e.ctrlKey||e.metaKey)){e.preventDefault();void send();}}}></textarea></label>
  <small>Google receives this conversation when you send a message.</small>
  <button disabled={busy||!model||!draft.trim()} onclick={send}>{busy?'Working…':'Send'}</button>
{/if}

<style>
  .conversation {flex:1;overflow:auto;min-height:2em}
  article {margin:.8em 0;white-space:pre-wrap;overflow-wrap:anywhere;user-select:text}
  .actions {display:flex;gap:6px;flex-wrap:wrap}
  p {margin:0}
</style>
