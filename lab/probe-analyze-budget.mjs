// One ANALYZE-only diagnostic request using the existing DeepSeek slot. No retries.
// Never prints credentials, private prompt, reasoning text, or generated contents.
import {readFile,mkdir,writeFile} from 'node:fs/promises';
import {join} from 'node:path';
import {root,parseEnv} from './config.mjs';
const env=parseEnv(await readFile(join(root,'.env'),'utf8'));
const base=new URL(env.ANALYZE_BASE_URL);
if(base.protocol!=='https:'||base.hostname!=='api.deepseek.com'||base.username||base.password||base.search)throw Error('This probe is limited to the configured official DeepSeek endpoint.');
const code=await readFile(join(root,'src/pipeline.rs'),'utf8');
const instructions=JSON.parse(code.match(/const ANALYSIS: &str = ("(?:[^"\\]|\\.)*");/)[1]);
const original=JSON.parse(await readFile(join(root,'projects/1795752441707-11.json'),'utf8'));
const budget=Number(env.ANALYZE_MAX_OUTPUT_TOKENS||32768);
const start=Date.now();
const response=await fetch(base.href.replace(/\/$/,'')+'/responses',{method:'POST',headers:{authorization:`Bearer ${env.ANALYZE_API_KEY}`,'content-type':'application/json'},body:JSON.stringify({model:env.ANALYZE_MODEL,instructions,input:'Return a valid JSON object for the following task.\n\n'+original.problem,max_output_tokens:budget,store:false,text:{format:{type:'json_object'}},...(env.ANALYZE_REASONING_EFFORT?{reasoning:{effort:env.ANALYZE_REASONING_EFFORT}}:{})}),signal:AbortSignal.timeout(600000)});
const value=await response.json();
const text=(value.output??[]).filter(v=>v.type==='message').flatMap(m=>m.content??[]).filter(c=>c.type==='output_text').map(c=>c.text).join('');
let valid=false;try{const plan=JSON.parse(text);valid=['givens','principles','visualPlan','assumptions'].every(k=>Array.isArray(plan[k]));}catch{}
const result={http:response.status,status:value.status,reason:value.incomplete_details?.reason,budget,outputTokens:value.usage?.output_tokens,reasoningTokens:value.usage?.output_tokens_details?.reasoning_tokens,validAnalysis:valid,analysisCharacters:text.length,elapsedMs:Date.now()-start,requests:1};
await mkdir(join(root,'.lab-runtime/analyze-budget-fix'),{recursive:true});await writeFile(join(root,'.lab-runtime/analyze-budget-fix/probe.json'),JSON.stringify(result,null,2));
console.log(JSON.stringify(result));
if(!response.ok||value.status!=='completed'||!valid)process.exitCode=1;
