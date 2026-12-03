<script lang="ts">
  import type {Page, PageVersion} from './model';

  let {page, versions, selected}: {page:Page; versions:PageVersion[]; selected?:PageVersion} = $props();
  let baselineId = $state('');
  const available = $derived(versions.slice(selected ? versions.findIndex(v=>v.id===selected.id)+1 : 0));
  const baseline = $derived(available.find(v=>v.id===baselineId) ?? available[0]);
  const summary = $derived.by(()=>{
    if (!baseline) return;
    const before = baseline.page;
    const oldItems = new Map(before.items.map(item=>[item.id,item]));
    const newItems = new Map(page.items.map(item=>[item.id,item]));
    const added = page.items.filter(item=>!oldItems.has(item.id));
    const removed = before.items.filter(item=>!newItems.has(item.id));
    const modified = page.items.filter(item=>oldItems.has(item.id) && JSON.stringify(oldItems.get(item.id))!==JSON.stringify(item));
    const fields = [
      ['Name',before.name,page.name],
      ['Description',before.description??'',page.description??''],
      ['Page image',before.coverImage,page.coverImage],
      ['Parent',before.parentId,page.parentId],
      ['Page type',!!before.folder,!!page.folder],
      ['Tags',before.departments??[],page.departments??[]],
      ['Connections',before.connections??[],page.connections??[]],
      ['Conversations',before.threads??[],page.threads??[]],
    ].filter(([,oldValue,newValue])=>JSON.stringify(oldValue)!==JSON.stringify(newValue)).map(([name])=>String(name));
    return {added,modified,removed,fields};
  });
</script>

<div class="changes">
  <h3>Changes</h3>
  {#if baseline && summary}
    <label>Compare with
      <select value={baseline.id} onchange={e=>baselineId=e.currentTarget.value}>
        {#each available as version (version.id)}
          <option value={version.id}>{version.date?new Date(version.date).toLocaleString():'Initial snapshot'}{version.author?' · '+version.author.name:''}</option>
        {/each}
      </select>
    </label>
    {#each [{name:'Added',items:summary.added},{name:'Modified',items:summary.modified},{name:'Removed',items:summary.removed}] as group}
      <details open={group.items.length>0}>
        <summary>{group.name} · {group.items.length}</summary>
        {#if group.items.length}<ul>{#each group.items as item (item.id)}<li>{item.name} <small>{item.kind}</small></li>{/each}</ul>{/if}
      </details>
    {/each}
    {#if summary.fields.length}<p>Page changes · {summary.fields.join(', ')}</p>{/if}
    {#if !summary.added.length && !summary.modified.length && !summary.removed.length && !summary.fields.length}<p>No changes between these versions.</p>{/if}
  {:else}<p>No earlier snapshot to compare.</p>{/if}
</div>

<style>
  .changes{margin-block:12px;padding:12px;border:1px solid var(--line);border-radius:6px;display:grid;gap:8px}
  h3,p{margin:0}
  summary{cursor:pointer}
</style>
