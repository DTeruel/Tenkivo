import MarkdownIt from 'markdown-it';
const parser=new MarkdownIt({html:false,linkify:true});
// Allow only the underline element among inline HTML tags.
parser.inline.ruler.before('html_inline','underline',(state,silent)=>{
  const tag=state.src.slice(state.pos).match(/^<\/?u>/i)?.[0];
  if(!tag)return false;
  if(!silent)state.push('html_inline','',0).content=tag.toLowerCase();
  state.pos+=tag.length;
  return true;
});
export const renderMarkdown=(text:string)=>parser.render(text);
export function looksLikeMarkdown(text:string){
  return parser.parse(text,{}).some(token=>
    !['paragraph_open','paragraph_close','inline'].includes(token.type) ||
    token.children?.some(child=>!['text','softbreak'].includes(child.type)));
}
