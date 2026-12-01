import {runCline} from './worker.mjs';
try{
 const result=await runCline({system:'You are a JSON-only generator. No tools, no files, no commands. Return exactly one JSON object. For this connection test return {"ok":true}.',prompt:'Return only {"ok":true}.',timeout:60});
 console.log(JSON.stringify({ok:JSON.parse(result.text).ok,model:result.model,jobDir:result.jobDir}));
}catch(error){console.error(error.message);process.exitCode=1;}
