import {shareSnapshot} from './projectSnapshot';
import type {DepartmentInfo, Destination, Page} from './model';

export function duplicatePages(originals:Page[],parent:string|undefined,existing:Page[],sourceTags:DepartmentInfo[],targetTags:DepartmentInfo[]){
  const copies=shareSnapshot(originals);
  const pages=new Map(originals.map(p=>[p.id,crypto.randomUUID()]));
  const objects=new Map(originals.map(p=>[p.id,new Map(p.items.map(o=>[o.id,crypto.randomUUID()]))]));
  const available=new Map(existing.map(p=>[p.id,new Set(p.items.map(o=>o.id))]));
  const addedTags:DepartmentInfo[]=[];
  const missing=new Set<string>();
  function tag(id:string){
    const original=sourceTags.find(t=>t.id===id);
    if(!original)return id;
    const match=[...targetTags,...addedTags].find(t=>t.name.toLowerCase()===original.name.toLowerCase());
    if(match)return match.id;
    const copy={...original};
    if(targetTags.some(t=>t.id===id) || addedTags.some(t=>t.id===id))copy.id=crypto.randomUUID();
    addedTags.push(copy);
    return copy.id;
  }
  function destination(to:Destination):Destination|undefined{
    if(to.url)return to;
    const pageId=pages.get(to.pageId);
    if(pageId){
      const itemId=to.itemId && objects.get(to.pageId)?.get(to.itemId);
      if(!to.itemId || itemId)return {pageId,itemId};
    }else if(available.has(to.pageId) && (!to.itemId || available.get(to.pageId)!.has(to.itemId)))return to;
    missing.add(to.pageId+(to.itemId?'#'+to.itemId:''));
  }
  for(const p of copies){
    const ids=objects.get(p.id)!;
    p.id=pages.get(p.id)!;
    p.parentId=(p.parentId && pages.get(p.parentId)) || parent;
    p.departments=p.departments?.map(tag);
    for(const thread of [p,...p.items].flatMap(o=>o.threads??[])){
      thread.id=crypto.randomUUID();
      for(const message of thread.messages)message.id=crypto.randomUUID();
    }
    for(const o of p.items){
      o.id=ids.get(o.id)!;
      if(o.parent)o.parent=ids.get(o.parent);
      if(o.target)o.target=destination({pageId:o.target})?.pageId;
      if(o.link)o.link=destination(o.link);
      o.textLinks=o.textLinks?.flatMap(link=>{
        const to=destination(link.to);
        return to?[{...link,to}]:[];
      });
      if(o.markdown)o.body=o.body.replace(/(\]\(<?)tenkivo:([^\s)>]+)(>?\))/g,(_match,start,ref:string,end)=>{
        const [pageId,itemId]=ref.split('#').map(decodeURIComponent);
        const to=destination({pageId,itemId});
        return start+(to?'tenkivo:'+encodeURIComponent(to.pageId)+(to.itemId?'#'+encodeURIComponent(to.itemId):''):'')+end;
      });
      if(o.department)o.department=tag(o.department);
      o.departments=o.departments?.map(tag);
    }
    for(const connection of p.connections??[]){
      connection.id=crypto.randomUUID();
      connection.from.objectId=ids.get(connection.from.objectId)!;
      connection.to.objectId=ids.get(connection.to.objectId)!;
    }
  }
  return {copies,addedTags,missing};
}
