<script lang="ts">
  import {onMount} from 'svelte';
  import {invoke,recordError} from './diagnostics.svelte';
  import {savedKey,rememberKey,disconnect} from './gemini';
  type Insert=(source:string,name:string,w:number,h:number)=>boolean;
  let {enabled,destination}:{enabled:boolean;destination:()=>Insert}=$props();
  let account=$state(''),token=$state(''),connected=$state(false),loading=$state(true),working=$state(false);
  let prompt=$state(''),notice=$state(''),preview=$state(''),title=$state(''),w=0,h=0,sequence=0;
  function fail(e:unknown){notice=String(e);recordError('AI Image Generator',notice);}
  onMount(()=>{
    void savedKey('cloudflare').then(value=>{
      if(value){({account,token}=JSON.parse(value));connected=true;}
    }).catch(fail).finally(()=>loading=false);
    return ()=>{sequence++;};
  });
  async function connect(){
    try{account=account.trim();token=token.trim();await rememberKey(JSON.stringify({account,token}),'cloudflare');connected=true;notice='';}catch(e){fail(e);}
  }
  async function logout(){
    try{await disconnect('cloudflare');account='';token='';connected=false;notice='';}catch(e){fail(e);}
  }
  async function generate(){
    if(working || !enabled || !prompt.trim())return;
    const run=++sequence,insert=destination(),name=prompt.trim().slice(0,80);
    working=true;notice='';
    try{
      const source=await invoke<string>('generate_cloudflare_image',{account,token,prompt:prompt.trim()});
      if(run!==sequence)return;
      const img=new Image();img.src=source;await img.decode();
      if(run!==sequence)return;
      w=img.naturalWidth;h=img.naturalHeight;title=name;preview=source;
      notice=insert(source,name,w,h)?'Image added to the canvas.':'Image ready. Choose an editable canvas to insert it.';
    }catch(e){if(run===sequence)fail(e);}finally{if(run===sequence)working=false;}
  }
</script>
<div class="generator">
  {#if loading}<small>Loading connection…</small>
  {:else if !connected}
    <p>Use a Workers Free account for the daily free allowance. Copy your account ID and create an API token with Workers AI permissions.</p>
    <button onclick={()=>invoke('open_web',{url:'https://developers.cloudflare.com/workers-ai/get-started/rest-api/'}).catch(fail)}>Cloudflare setup ↗</button>
    <label>Account ID<input bind:value={account}/></label>
    <label>API token<input type="password" autocomplete="off" bind:value={token}/></label>
    <button disabled={!/^[a-f\d]{32}$/i.test(account.trim())||!token.trim()} onclick={connect}>Save connection</button>
  {:else}
    <div class="row"><strong>FLUX.1 Schnell</strong><button disabled={working} onclick={logout}>Disconnect</button></div>
    <label>Image prompt<textarea rows="4" maxlength="2048" bind:value={prompt} disabled={working}
      onkeydown={e=>{if((e.ctrlKey||e.metaKey)&&e.key==='Enter'){e.preventDefault();void generate();}}}></textarea></label>
    {#if !enabled}<small>Open a canvas in edit mode to generate an image.</small>{/if}
    <div><button disabled={!enabled||working||!prompt.trim()} onclick={generate}>{working?'Generating…':'Generate image'}</button>
      {#if working}<button onclick={()=>{sequence++;working=false;notice='Cancelled locally.';}}>Cancel</button>{/if}</div>
  {/if}
  {#if notice}<small role="status">{notice}</small>{/if}
  {#if preview}<img src={preview} alt={title}/><button disabled={!enabled||working} onclick={()=>{if(destination()(preview,title,w,h))notice='Image added to the canvas.';}}>Insert again in current canvas</button>{/if}
</div>
<style>
  .generator{display:grid;gap:10px}.generator p{margin:0}.generator img{width:100%;border-radius:5px}
  button{border-color:var(--line);background:var(--paper)}
</style>
