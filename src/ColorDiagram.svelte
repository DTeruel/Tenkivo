<script lang="ts">
  let {color,disabled,apply}:{color:string;disabled:boolean;apply:(value:string)=>void}=$props();
  let lastHue=$state(0);
  let lastSaturation=$state(0);
  let hsv=$derived.by(()=>{
    const [r,g,b]=[1,3,5].map(i=>parseInt(color.slice(i,i+2),16)/255);
    const v=Math.max(r,g,b),delta=v-Math.min(r,g,b);
    const sector=r===v?(g-b)/delta:g===v?2+(b-r)/delta:4+(r-g)/delta;
    return {h:delta?(sector*60+360)%360:lastHue,s:v?delta/v:lastSaturation,v};
  });
  function choose(h:number,s:number,v:number){
    lastHue=h; lastSaturation=s;
    const hex=[5,3,1].map(offset=>{
      const k=(offset+h/60)%6;
      return Math.round(255*v*(1-s*Math.max(0,Math.min(k,4-k,1)))).toString(16).padStart(2,'0');
    }).join('');
    if('#'+hex!==color.toLowerCase())apply('#'+hex);
  }
  function sample(e:PointerEvent){
    const rect=(e.currentTarget as HTMLElement).getBoundingClientRect();
    const clamp=(n:number)=>Math.max(0,Math.min(1,n));
    choose(hsv.h,clamp((e.clientX-rect.left)/rect.width),clamp(1-(e.clientY-rect.top)/rect.height));
  }
</script>
<button type="button" class="plane" {disabled} aria-label="Saturation and brightness" title="Adjust saturation and brightness"
  style:--hue={hsv.h} onpointerdown={e=>{if(e.button===0){e.currentTarget.setPointerCapture(e.pointerId);sample(e);}}}
  onpointermove={e=>{if(e.currentTarget.hasPointerCapture(e.pointerId))sample(e);}}
  onkeydown={e=>{
    if(!['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key))return;
    e.preventDefault();e.stopPropagation();
    choose(hsv.h,Math.max(0,Math.min(1,hsv.s+(Number(e.key==='ArrowRight')-Number(e.key==='ArrowLeft'))*.02)),
      Math.max(0,Math.min(1,hsv.v+(Number(e.key==='ArrowUp')-Number(e.key==='ArrowDown'))*.02)));
  }}>
  <span style:left={hsv.s*100+'%'} style:top={(1-hsv.v)*100+'%'}></span>
</button>
<input class="hue" type="range" aria-label="Hue" min="0" max="359" {disabled} value={Math.round(hsv.h)}
  oninput={e=>choose(e.currentTarget.valueAsNumber,hsv.s,hsv.v)}/>
<style>
  button.plane,button.plane:hover:not(:disabled){position:relative;width:100%;height:92px;padding:0;border:1px solid var(--line);overflow:hidden;touch-action:none;cursor:crosshair;background:linear-gradient(to top,#000,transparent),linear-gradient(to right,#fff,transparent),hsl(var(--hue) 100% 50%)}
  .plane span{position:absolute;width:10px;height:10px;border:2px solid white;box-shadow:0 0 0 1px black;border-radius:50%;transform:translate(-50%,-50%);pointer-events:none}
  .hue{appearance:none;width:100%;height:12px;padding:0;margin:4px 0;background:linear-gradient(to right,red,yellow,lime,cyan,blue,magenta,red);border-radius:8px}
  .hue::-webkit-slider-thumb{appearance:none;width:12px;height:16px;border:2px solid white;border-radius:5px;box-shadow:0 0 0 1px black;background:transparent}
</style>
