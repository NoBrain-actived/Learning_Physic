// Offline test: Cline must load a large workspace task without argv limits.
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {randomUUID} from 'node:crypto';
import {mkdir,writeFile,readFile,chmod,rm} from 'node:fs/promises';
import {join} from 'node:path';
import {providerProfile,withoutCredentialEnvironment,root,runtime,cli} from './config.mjs';
const dir=join(runtime,`offline-context-test-${randomUUID()}`);const data=join(dir,'data'),cwd=join(dir,'job');
let captured;
let server;
try{
  await mkdir(join(data,'settings'),{recursive:true});await mkdir(cwd,{recursive:true});
  await writeFile(join(cwd,'AGENTS.md'),'# Task context\nLONG_CONTEXT_START\n'+'Context data. '.repeat(5000)+'\nLONG_CONTEXT_END\nReturn JSON only.',{mode:0o600});
  server=createServer(async(req,res)=>{let body='';for await(const chunk of req)body+=chunk;captured=JSON.parse(body);res.writeHead(400,{'content-type':'application/json'});res.end(JSON.stringify({error:{message:'Offline test: request captured'}}));});
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  const profile=providerProfile({XINGCHI_API_KEY:'offline-test-key',XINGCHI_MODEL:'gpt-6.1-sol'});
 profile.providers['openai-compatible'].settings.baseUrl=`http://127.0.0.1:${server.address().port}/v1`;
  const providerPath=join(data,'settings/providers.json');
  await writeFile(providerPath,JSON.stringify(profile),{mode:0o600});await chmod(providerPath,0o600);
 await writeFile(join(data,'settings/global-settings.json'),await readFile(join(runtime,'cline-config/data/settings/global-settings.json')));
 await writeFile(join(data,'settings/cline_mcp_settings.json'),'{}');
  const env={...withoutCredentialEnvironment(process.env),CLINE_DIR:dir,CLINE_DATA_DIR:data,CLINE_SESSION_BACKEND_MODE:'local',CLINE_LOG_PATH:join(dir,'cline.log'),DO_NOT_TRACK:'1'};
 const child=spawn(process.execPath,[cli,'--config',dir,'--data-dir',data,'--hooks-dir',join(runtime,'empty-hooks'),'--cwd',cwd,'--json','--auto-approve','false','--retries','1','--timeout','15','--provider','openai-compatible','--model','gpt-6.1-sol','--','Return JSON for the task context.'],{cwd,env,windowsHide:true,stdio:'ignore'});
 await new Promise((resolve,reject)=>{child.once('close',resolve);child.once('error',reject);});
 const text=JSON.stringify(captured||{});
 const ok=text.includes('LONG_CONTEXT_START')&&text.includes('LONG_CONTEXT_END');
 console.log(JSON.stringify({offline:true,largeContextLoaded:ok,requestBytes:Buffer.byteLength(text)}));
 if(!ok)process.exitCode=1;
}finally{
 if(server?.listening){server.closeAllConnections();await new Promise(resolve=>server.close(resolve));}
 await rm(dir,{recursive:true,force:true});
}
