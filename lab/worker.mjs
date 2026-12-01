import {spawn} from 'node:child_process';
import {mkdir,writeFile,rm} from 'node:fs/promises';
import {renameSync,unlinkSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {randomUUID} from 'node:crypto';
import {prepare,jobConfigPaths,withoutCredentialEnvironment,cli,runtime} from './config.mjs';

const outputLimits={stdout:2_000_000,pending:400_000,stderr:200_000};

export const redact=(text,key)=>key?String(text).replaceAll(key,'[REDACTED]'):String(text);
export function clineEnvironment(source,paths){
 return {...withoutCredentialEnvironment(source),CLINE_DIR:paths.configDir,CLINE_DATA_DIR:paths.dataDir,CLINE_SESSION_BACKEND_MODE:'local',CLINE_LOG_PATH:paths.logPath,DO_NOT_TRACK:'1'};
}
export function overOutputLimits(stdout,pending,stderr){
 return Buffer.byteLength(stdout)>outputLimits.stdout||Buffer.byteLength(pending)>outputLimits.pending||Buffer.byteLength(stderr)>outputLimits.stderr;
}
function writeProgress(value){
 const destination=join(runtime,'progress.json'),temporary=`${destination}.${randomUUID()}.tmp`;
 try{writeFileSync(temporary,JSON.stringify(value),{mode:0o600});renameSync(temporary,destination);}
 catch{try{unlinkSync(temporary);}catch{}}
}
export function responsePhase(event){
 if(event.type!=='agent_event'||event.event?.type!=='content_start')return null;
 return event.event.contentType==='reasoning'?'reasoning':event.event.contentType==='text'?'generating':null;
}
export function compactEvent(line){
 try{const event=JSON.parse(line);if(event.type==='agent_event'&&event.event){delete event.event.accumulated;}return JSON.stringify(event)+'\n';}
 catch{return line.slice(0,1000)+'\n';}
}
export function extractFinal(stdout){
 let final;
 for(const line of stdout.split(/\r?\n/)){
  try{
   const event=JSON.parse(line);
   if(event.type!=='run_result')continue;
   if(event.finishReason!==undefined&&event.finishReason!=='completed'){
    final=undefined;
    continue;
   }
   final=typeof event.text==='string'&&event.text.trim()?event.text:undefined;
  }catch{
   if(/^\s*\{\s*"type"\s*:\s*"run_result"/.test(line))final=undefined;
  }
 }
 if(!final)throw Error('Cline did not return a final result.');
 return final;
}
async function killTree(child){
 if(!child.pid)return;
 if(process.platform==='win32')await new Promise(resolve=>{
  const stop=spawn('taskkill.exe',['/PID',String(child.pid),'/T','/F'],{windowsHide:true,stdio:'ignore'});
  stop.once('close',resolve);stop.once('error',resolve);
 });
 else{
  child.kill('SIGTERM');
  const force=setTimeout(()=>{if(child.exitCode===null&&child.signalCode===null)child.kill('SIGKILL');},1000);
  force.unref?.();child.once('close',()=>clearTimeout(force));
 }
}
export async function runCline({system,prompt,timeout=180,requestId='',provider,jobDir:requestedJobDir,configDir:requestedConfigDir}){
 const jobDir=requestedJobDir??join(runtime,'jobs',randomUUID());
 const paths=requestedConfigDir?{configDir:requestedConfigDir,dataDir:join(requestedConfigDir,'data')}:jobConfigPaths(jobDir);
 await mkdir(jobDir,{recursive:true,mode:0o700});
 let contextPath,timer;
 try{
  const {settings}=await prepare(provider??undefined,paths);
  const startedAt=Date.now();let phase='waiting',responseEvents=0,lastEventAt=null,lastSaved=0;
  const saveProgress=()=>writeProgress({requestId:redact(requestId,settings.XINGCHI_API_KEY),startedAt,phase,responseEvents,lastEventAt,model:redact(settings.XINGCHI_MODEL,settings.XINGCHI_API_KEY),effort:settings.XINGCHI_REASONING_EFFORT??'xhigh',timeoutSeconds:timeout});
  saveProgress();
  const env=clineEnvironment(process.env,{...paths,logPath:join(jobDir,'cline.log')});
  const fullPrompt=`${system}\n\nTASK:\n${prompt}`;
  let argumentPrompt=fullPrompt;
  if(fullPrompt.length>24000){
   // Real Cline automatically includes workspace AGENTS.md in its context.
   // This avoids Windows argv limits without enabling any filesystem tools.
   contextPath=join(jobDir,'AGENTS.md');
   await writeFile(contextPath,fullPrompt,{mode:0o600});
   argumentPrompt='Perform the complete task specified in the workspace AGENTS.md context. Return its complete requested JSON object only. Do not use tools or change files.';
  }
  const args=[cli,'--config',paths.configDir,'--data-dir',paths.dataDir,'--hooks-dir',join(runtime,'empty-hooks'),'--cwd',jobDir,'--json','--auto-approve','false','--compaction','off','--retries','1','--timeout',String(timeout),'--thinking',settings.XINGCHI_REASONING_EFFORT??'xhigh','--provider','openai-compatible','--model',settings.XINGCHI_MODEL||'gpt-6.1-sol','--',argumentPrompt];
  const child=spawn(process.execPath,args,{cwd:jobDir,env,windowsHide:true,stdio:['pipe','pipe','pipe']});
  let stdout='',stderr='',aborted=false;
  const abort=()=>{if(!aborted){aborted=true;void killTree(child);}};
  timer=setTimeout(abort,(timeout+10)*1000);
  let pending='';child.stdout.setEncoding('utf8');
  child.stdout.on('data',chunk=>{
   pending+=chunk;let index;
   while((index=pending.indexOf('\n'))>=0){
    const line=pending.slice(0,index);stdout+=compactEvent(line);pending=pending.slice(index+1);
    try{
     const event=JSON.parse(line),next=responsePhase(event);
     if(event.type==='agent_event'){
      if(next){phase=next;responseEvents++;}
      lastEventAt=Date.now();
      if(lastEventAt-lastSaved>1000){saveProgress();lastSaved=lastEventAt;}
     }
    }catch{}
   }
   if(overOutputLimits(stdout,pending,stderr))abort();
  });
  child.stderr.on('data',chunk=>{stderr+=chunk;if(overOutputLimits(stdout,pending,stderr))abort();});
  child.stdin.on('error',()=>{});child.stdin.end();
  let code;
  try{code=await new Promise((resolve,reject)=>{child.once('close',resolve);child.once('error',reject);});}finally{clearTimeout(timer);timer=undefined;}
  if(pending)stdout+=compactEvent(pending);
  phase=aborted||code!==0?'failed':'finished';saveProgress();
  const safeOut=redact(stdout,settings.XINGCHI_API_KEY),safeErr=redact(stderr,settings.XINGCHI_API_KEY);
  await writeFile(join(jobDir,'events.ndjson'),safeOut);await writeFile(join(jobDir,'stderr.txt'),safeErr);
  if(aborted)throw Error('Cline timed out or exceeded output limits.');
  if(code!==0)throw Error(`Cline failed (${code}): ${safeErr.slice(-1000)||safeOut.slice(-1000)}`);
  try{return {text:extractFinal(safeOut),model:settings.XINGCHI_MODEL,jobDir};}
  catch{throw Error(`Cline returned no final JSON. Diagnostic: ${safeErr.slice(-600)||safeOut.slice(-600)}`);}
 }finally{
  if(timer)clearTimeout(timer);
  if(contextPath)await rm(contextPath,{force:true});
  await rm(paths.configDir,{recursive:true,force:true});
  await rm(join(jobDir,'cline.log'),{force:true});
 }
}
