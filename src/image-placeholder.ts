export async function renderImagePlaceholder(width:number,height:number,text:string,logoUrl:string):Promise<File>{
  const canvas=document.createElement('canvas');
  canvas.width=width;
  canvas.height=height;
  const context=canvas.getContext('2d');
  if(!context)throw Error('Could not create the placeholder image.');

  const background=context.createLinearGradient(0,0,width,height);
  background.addColorStop(0,'#2d3748');
  background.addColorStop(1,'#181e29');
  context.fillStyle=background;
  context.fillRect(0,0,width,height);

  const unit=Math.min(width,height);
  const logo=new Image();
  logo.src=logoUrl;
  await logo.decode();
  const mark=unit*.62;
  context.globalAlpha=text?0.12:0.23;
  context.drawImage(logo,(width-mark)/2,(height-mark)/2,mark,mark);
  context.globalAlpha=1;

  if(text){
    const font=Math.max(1,Math.min(unit*.14,height/(text.split('\n').length*1.6)));
    context.font='600 '+font+'px system-ui, sans-serif';
    context.textAlign='center';
    context.textBaseline='middle';
    context.fillStyle='#f3f6fc';
    const lines=text.split('\n').flatMap(paragraph=>{
      const wrapped:string[]=[];
      let line='';
      for(const word of paragraph.split(/\s+/)){
        const next=line?line+' '+word:word;
        if(line && context.measureText(next).width>width*.84){wrapped.push(line);line=word;}
        else line=next;
      }
      return [...wrapped,line];
    });
    const lineHeight=Math.min(font*1.25,height*.8/lines.length);
    if(lineHeight<font)context.font='600 '+lineHeight+'px system-ui, sans-serif';
    lines.forEach((line,index)=>context.fillText(line,width/2,height/2+(index-(lines.length-1)/2)*lineHeight,width*.84));
  }

  const blob=await new Promise<Blob>((resolve,reject)=>{
    canvas.toBlob(result=>result?resolve(result):reject(Error('Could not encode the placeholder image.')),'image/png');
  });
  return new File([blob],'Image placeholder '+width+' × '+height+'.png',{type:'image/png'});
}
