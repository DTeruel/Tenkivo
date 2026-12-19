// Serialize original reads and decodes, including attachments. Skip stale requests before IO.
let tail=Promise.resolve();
export function queuePreview(read:()=>Promise<string|Blob>, edge:number, signal:AbortSignal){
  const task=tail.then(async()=>{
    if(signal.aborted)return;
    const source=await read();
    if(signal.aborted)return;
    let blob:Blob;
    if(typeof source!=='string')blob=source;
    else{
      if(!/^data:image\/(png|jpe?g|webp|bmp);base64,/i.test(source))return source;
      // Decode in small blocks. Native WebViews can block fetch(data:) via CSP.
      const parts:Uint8Array<ArrayBuffer>[]=[];
      for(let i=source.indexOf(',')+1;i<source.length;i+=65536){
        const chars=atob(source.slice(i,i+65536));
        const bytes=new Uint8Array(chars.length);
        for(let j=0;j<chars.length;j++)bytes[j]=chars.charCodeAt(j);
        parts.push(bytes);
      }
      blob=new Blob(parts,{type:source.slice(5,source.indexOf(';'))});
      parts.length=0;
    }
    if(blob.type==='image/gif')return blob;
    if(signal.aborted)return;
    // Keep animated formats alive. acTL precedes the first frame in APNG.
    const head=await blob.slice(0,1024).text();
    if(head.includes('acTL') || head.includes('ANIM'))return blob;
    const bitmap=await createImageBitmap(blob);
    const canvas=document.createElement('canvas');
    try{
      if(signal.aborted)return;
      const scale=edge/Math.max(bitmap.width,bitmap.height);
      if(scale>=1)return blob;
      canvas.width=Math.max(1,Math.round(bitmap.width*scale));
      canvas.height=Math.max(1,Math.round(bitmap.height*scale));
      const ctx=canvas.getContext('2d');
      if(!ctx)throw Error('Image preview unavailable');
      ctx.drawImage(bitmap,0,0,canvas.width,canvas.height);
      bitmap.close();
      const result=await new Promise<Blob|null>(resolve=>canvas.toBlob(resolve,'image/webp',.94));
      if(!result)throw Error('Image preview unavailable');
      return result;
    }finally{
      bitmap.close();
      canvas.width=canvas.height=0;
    }
  });
  tail=task.then(()=>{},()=>{});
  return task;
}
