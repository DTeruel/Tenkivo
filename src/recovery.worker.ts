import {persistDraft, removeDraft} from './recovery';
let queue=Promise.resolve();
self.onmessage=({data})=>{
  queue=queue.then(()=>data.remove?removeDraft(data.key,data.session):persistDraft(data.header,data.document,data.changes))
    .then(()=>self.postMessage({id:data.id}),error=>self.postMessage({id:data.id,error:String(error)}));
};
