import {readFile} from 'node:fs/promises';
import {resolve,sep,dirname,basename,join} from 'node:path';
import {runCline} from './worker.mjs';
import {runtime} from './config.mjs';
import {normalizeSceneOutput} from './scene-output.mjs';
try{
 const file=resolve(process.argv[2]||'');
 if(!file.startsWith(resolve(runtime,'inputs')+sep))throw Error('Invalid lab input path.');
 const inputDir=dirname(file),inputRoot=resolve(runtime,'inputs'),jobId=basename(inputDir);
 if(resolve(dirname(inputDir))!==inputRoot||!/^[A-Za-z0-9-]{1,100}$/.test(jobId))throw Error('Invalid lab input path.');
 const input=JSON.parse(await readFile(file,'utf8'));
 if(typeof input.system!=='string'||typeof input.prompt!=='string'||input.system.length+input.prompt.length>300000)throw Error('Cline task exceeds the context safety limit.');
 const timeout=Math.min(600,Math.max(15,Number(input.timeout)||180));
 const result=await runCline({...input,timeout,jobDir:join(runtime,'jobs',jobId),configDir:join(inputDir,'cline-config')});
 // The Rust endpoint owns JSON/schema validation and its specific user errors.
 const text=normalizeSceneOutput(result.text);
 if(Buffer.byteLength(text)>200_000)throw Error('Cline scene exceeds the response limit.');
 console.log(JSON.stringify({model:result.model,content:text,jobDir:result.jobDir}));
}catch(error){console.error(error.message);process.exitCode=1;}
