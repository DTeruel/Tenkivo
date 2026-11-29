<script lang="ts">
  import {invoke} from './diagnostics.svelte';
  import CanvasImage from './CanvasImage.svelte';
  import type {Attachment,ImageCrop} from './model';
  let {project,attachment,...image}:{project:string;attachment:Attachment;name:string;
    crop?:ImageCrop;draft?:ImageCrop;onCrop?:(crop:ImageCrop)=>void;zoom:number;rotation?:number}=$props();
  let data=$derived(invoke<string>('attachment_image',{project,attachment:{...attachment}}));
</script>
{#await data}<small>Loading image…</small>{:then src}<CanvasImage {src} {...image}/>{:catch}<small>× Image unavailable</small>{/await}
