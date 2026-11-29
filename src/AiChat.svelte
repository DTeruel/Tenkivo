<script lang="ts">
  import {onMount,tick} from 'svelte';
  import {savedKey,rememberKey,disconnect,listModels,reply,checkModel,ModelUnavailable,type Message} from './gemini';
  import {invoke,recordError} from './diagnostics.svelte';
  let {identity}:{identity:string}=$props();
  const controller=new AbortController();
  let secret=$state(''),entry=$state(''),draft=$state(''),model=$state(''),error=$state(''),busy=$state(true);
  type Session={id:string;messages:Message[]};
  let sessions=$state<Session[]>([]),active=$state(''),expanded=$state<Record<string,boolean>>({});
  let pending=$state<AbortController>();
  let models=$state<{id:string;name:string}[]>([]);
  let end=$state<HTMLElement>();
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
        sessions=chat.sessions??(chat.messages?.length?[{id:crypto.randomUUID(),messages:chat.messages}]:[]);
        model=chat.model??'';
        secret=await savedKey();if(secret)await refresh(secret);
      }catch(e){fail(e);}finally{busy=false;await scroll();}
    })();
    const timer=setInterval(()=>{if(!busy)expire();},1000);
    return ()=>{clearInterval(timer);controller.abort();pending?.abort();};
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
    const session=sessions.find(item=>item.id===active);
    const id=session?.id??crypto.randomUUID();
    const outgoing:Message[]=[...(session?.messages??[]),{role:'user',text:draft.trim()}];
    const request=new AbortController();
    pending=request;
    busy=true;error='';
    try{
      const text=await reply(secret,model,outgoing,request.signal);
      if(request.signal.aborted || controller.signal.aborted)return;
      const updated={id,messages:[...outgoing,{role:'model' as const,text}]};
      sessions=session?sessions.map(item=>item.id===id?updated:item):[...sessions,updated];
      active=id;expanded[id+':'+(outgoing.length-1)]=true;draft='';
      localStorage.setItem(storage(),JSON.stringify({model,sessions}));await scroll();
    }catch(e){
      if(request.signal.aborted || controller.signal.aborted)return;
      if(e instanceof ModelUnavailable && !controller.signal.aborted){
        const failed=model;
        block(failed,e);
        const index=models.findIndex(m=>m.id===failed);
        model=[...models.slice(index+1),...models.slice(0,index)].find(m=>!blocked[m.id])?.id??'';
        fail(new Error(e.label+'. '+(model?'Another model is selected. Send again to use it.':'No models are available right now.')));
      }else fail(e);
    }finally{pending=undefined;busy=false;}
  }
</script>

{#if !secret}
  <p>Connect a key from a free-tier Google AI Studio project. A project with billing enabled may incur charges.</p>
  <button onclick={()=>invoke('open_web',{url:'https://aistudio.google.com/apikey'}).catch(fail)}>Open Google AI Studio ↗</button>
  <label>API key<input type="password" autocomplete="off" bind:value={entry}/></label>
  <button disabled={busy||!entry.trim()} onclick={connect}>Connect</button>
{:else}
  <div class="actions">
    <button disabled={busy} onclick={connect}>Refresh models</button>
    <button onclick={()=>invoke('open_web',{url:'https://aistudio.google.com/rate-limit'}).catch(fail)}>View usage and limits ↗</button>
    <button disabled={busy} onclick={logout}>Disconnect</button>
  </div>
  <label>Gemini model<select disabled={busy} bind:value={model}>
    {#if !model}<option value="">No model available</option>{/if}
    {#each models as m}<option value={m.id} disabled={!!blocked[m.id]}>{m.name}{blocked[m.id]?' · '+blocked[m.id].label:''}</option>{/each}
  </select></label>
{/if}
{#if error}<p role="alert">{error}</p>{/if}
<div class="conversation" role="log">
  {#each sessions as session (session.id)}
    <section class="session" aria-label="Chat session">
      {#each session.messages as message,index}
        {#if message.role==='user'}
          {@const answer=session.messages[index+1]}
          <details bind:open={expanded[session.id+':'+index]}>
            <summary title={message.text}>{message.text.slice(0,80)}{message.text.length>80?'…':''}</summary>
            <article><strong>You</strong><div>{message.text}</div></article>
            {#if answer?.role==='model'}<article><strong>Gemini</strong><div>{answer.text}</div></article>{/if}
          </details>
        {/if}
      {/each}
      {#if active===session.id}<span bind:this={end}></span>
      {:else if secret}<button class="continue-session" disabled={busy} onclick={()=>{active=session.id;}}>Continue session</button>{/if}
    </section>
  {/each}
</div>
{#if secret}
  {#if active}<button disabled={busy} onclick={()=>{active='';}}>New chat</button>{/if}
  <label>Message<textarea rows="3" placeholder="Ask Gemini…" bind:value={draft} disabled={busy}
    onkeydown={e=>{if(e.key==='Enter'&&(e.ctrlKey||e.metaKey)){e.preventDefault();void send();}}}></textarea></label>
  <div class="composer-actions">
    <button disabled={busy||!model||!draft.trim()} onclick={send}>{pending?'Working…':'Send'}</button>
    {#if pending}<button onclick={()=>pending?.abort()}>Cancel</button>{/if}
  </div>
{/if}

<style>
  .conversation {flex:1;overflow:auto;min-height:2em}
  article {margin:.8em 0;white-space:pre-wrap;overflow-wrap:anywhere;user-select:text}
  details {padding:.5em;border-bottom:1px solid var(--line)}
  summary {cursor:pointer;overflow-wrap:anywhere}
  .session + .session {margin-top:.65em;border-top:1px solid var(--line)}
  .composer-actions {display:flex;gap:6px}
  .composer-actions button,.continue-session {border-color:var(--line);background:var(--paper)}
  .continue-session {margin-top:6px}
  .continue-session:hover:not(:disabled) {background:var(--wash)}
  .actions {display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1.25fr) minmax(0,1fr);gap:4px}
  .actions button {min-width:0;padding:5px 3px;border-color:var(--line);background:var(--paper);font-size:.85em;overflow-wrap:anywhere}
  .actions button:hover:not(:disabled) {background:var(--wash)}
  p {margin:0}
</style>
