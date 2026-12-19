<script lang="ts">
  import {invoke} from './diagnostics.svelte';
  import CanvasImage from './CanvasImage.svelte';
  import type {Attachment,ImageCrop} from './model';
  let {project,attachment,...image}:{project:string;attachment:Attachment;name:string;
    crop?:ImageCrop;draft?:ImageCrop;onCrop?:(crop:ImageCrop)=>void;zoom:number;rotation?:number}=$props();
  let read=$derived.by(()=>{
    const args={project,attachment:{...attachment}};
    return ()=>invoke<string>('attachment_image',args);
  });
</script>
<CanvasImage src={read} {...image}/>
