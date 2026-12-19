<script lang="ts">
  import {invoke} from './diagnostics.svelte';
  import {materializeAttachment} from './sharedAttachment';
  import CanvasImage from './CanvasImage.svelte';
  import type {Attachment,ImageCrop} from './model';
  let {project,repo,attachment,...image}:{project:string;repo?:string;attachment:Attachment;name:string;
    crop?:ImageCrop;draft?:ImageCrop;onCrop?:(crop:ImageCrop)=>void;zoom:number;rotation?:number}=$props();
  let read=$derived.by(()=>{
    const args={project,attachment:{...attachment}};
    const repository=repo;
    return async()=>{
      const attachment=await materializeAttachment(args.attachment,repository);
      const bytes=await invoke<ArrayBuffer>('canvas_image_bytes',{project:args.project,attachment});
      const ext=attachment.path.split('.').at(-1)?.toLowerCase();
      return new Blob([bytes],{type:'image/'+(ext==='jpg'?'jpeg':ext)});
    };
  });
</script>
<CanvasImage src={read} {...image}/>
