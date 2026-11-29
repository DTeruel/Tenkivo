<script lang="ts">
  import {onMount,tick} from 'svelte';
  import {savedKey,rememberKey,disconnect,listModels,reply,type Message} from './gemini';
  import {invoke,recordError} from './diagnostics.svelte';
  let {identity}:{identity:string}=$props();
  const controller=new AbortController();
  let secret=$state(''),entry=$state(''),draft=$state(''),model=$state(''),error=$state(''),busy=$state(true);
  let messages=$state<Message[]>([]),models=$state<{id:string;name:string}[]>([]);
  let end:HTMLElement;
  const storage=()=> 'tenkivo-ai-chat:'+identity;
  function fail(e:unknown){if(!controller.signal.aborted){error=String(e);recordError('AI Chat',error);}}
  async function refresh(key:string){
    const choices=await listModels(key,controller.signal);
    if(!choices.length)throw Error('No compatible Gemini chat models were found.');
    models=choices;
    if(!choices.some(m=>m.id===model))model=choices[0].id;
  }
  onMount(()=>{
    void (async()=>{
      try{
        const chat=JSON.parse(localStorage.getItem(storage())??'{}');
        messages=chat.messages??[];model=chat.model??'';
        secret=await savedKey();if(secret)await refresh(secret);
      }catch(e){fail(e);}finally{busy=false;await scroll();}
    })();
    return ()=>controller.abort();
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
    }catch(e){fail(e);}finally{busy=false;}
  }
</script>

{#if !secret}
  <p>Connect a key from a free-tier Google AI Studio project. A project with billing enabled may incur charges.</p>
  <button onclick={()=>invoke('open_web',{url:'https://aistudio.google.com/apikey'}).catch(fail)}>Open Google AI Studio ↗</button>
  <label>API key<input type="password" autocomplete="off" bind:value={entry}/></label>
  <button disabled={busy||!entry.trim()} onclick={connect}>Connect</button>
{:else}
  <label>Gemini model<select disabled={busy} bind:value={model}>{#each models as m}<option value={m.id}>{m.name}</option>{/each}</select></label>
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
