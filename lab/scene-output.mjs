// Only remove one surplus `}` directly before `]`. Never invent data or closers.
export function normalizeSceneOutput(raw){
 const text=raw.trim().replace(/^```(?:json)?\s*/,'').replace(/\s*```$/,'');
 try{JSON.parse(text);return text;}catch{}
 const stack=[];let quoted=false,escaped=false,removed=0,out='';
 for(let i=0;i<text.length;i++){
  const c=text[i];
  if(quoted){out+=c;if(escaped)escaped=false;else if(c==='\\')escaped=true;else if(c==='"')quoted=false;continue;}
  if(c==='"')quoted=true;
  else if(c==='{'||c==='[')stack.push(c);
  else if(c==='}'||c===']'){
   const expected=c==='}'?'{':'[';
   if(stack.at(-1)===expected)stack.pop();
   else if(c==='}'&&stack.at(-1)==='['&&/^\s*\]/.test(text.slice(i+1))&&removed===0){removed++;continue;}
   else return text;
  }
  out+=c;
 }
 if(removed!==1||quoted||stack.length)return text;
 try{JSON.parse(out);return out;}catch{return text;}
}
