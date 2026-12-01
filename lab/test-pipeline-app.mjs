// Full app test with loopback-only fake providers; no paid API calls.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {readFile} from 'node:fs/promises';
import {join} from 'node:path';
import {root,withoutCredentialEnvironment} from './config.mjs';
const sleep=ms=>new Promise(resolve=>setTimeout(resolve,ms));
const servers=[];let child,scene,kind='scene';const calls=[];
try{
 const urls={};
 for(const stage of ['ANALYZE','GENERATE','REVIEW']){
  const server=createServer(async(req,res)=>{
   try{
    assert.equal(req.url,'/responses');assert.equal(req.headers.authorization,`Bearer test-${stage}`);
    let text='';for await(const chunk of req)text+=chunk;
    const body=JSON.parse(text);assert.equal(body.model,`model-${stage}`);calls.push(stage);
    const value=stage==='ANALYZE'?{givens:['v=2m/s'],principles:['Chuyển động thẳng đều'],visualPlan:['Bóng đi sang phải'],assumptions:[]}
      :stage==='REVIEW'?{approved:true,issues:[],replacement:null}
      :kind==='scene'?scene:JSON.parse(await readFile(join(root,'render/demo.json'),'utf8'));
    res.writeHead(200,{'content-type':'application/json'});
    res.end(JSON.stringify({status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(value)}]}]}));
   }catch{res.writeHead(500);res.end('Offline provider assertion failed');}
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));servers.push(server);
  urls[stage]=`http://127.0.0.1:${server.address().port}`;
 }
 const portProbe=createServer();await new Promise(resolve=>portProbe.listen(0,'127.0.0.1',resolve));
 const port=portProbe.address().port;await new Promise(resolve=>portProbe.close(resolve));
  const env={...withoutCredentialEnvironment(process.env),AI_PIPELINE_ENABLED:'true',PORT:String(port),STATIC_ROOT:join(root,'web/dist')};
  for(const key of Object.keys(env))if(key.startsWith('XINGCHI_')||key.startsWith('LOCAL_AI_'))delete env[key];
 for(const stage of Object.keys(urls))Object.assign(env,{[`${stage}_BASE_URL`]:urls[stage],[`${stage}_MODEL`]:`model-${stage}`,[`${stage}_API_KEY`]:`test-${stage}`,[`${stage}_API_MODE`]:'responses',[`${stage}_REASONING_EFFORT`]:'',[`${stage}_TIMEOUT_SECONDS`]:'15'});
 child=spawn(join(root,'target/release/physics-studio-rust.exe'),[],{cwd:root,env,windowsHide:true,stdio:'ignore'});
 const base=`http://127.0.0.1:${port}`;
 let status;
 for(let i=0;i<50;i++){try{status=await(await fetch(base+'/api/status')).json();break;}catch{await sleep(100);}}
 assert.equal(status?.pipeline?.ready,true);assert.equal(status?.providers.api.available,true);
 assert.ok(!JSON.stringify(status).includes('test-ANALYZE'));
 scene=await(await fetch(base+'/api/demo')).json();
 const request={method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({provider:'api',problem:'Một quả bóng chuyển động đều với vận tốc 2 m/s.'})};
 const response=await fetch(base+'/api/analyze',request);const result=await response.json();
 assert.equal(response.status,200);assert.equal(result.source,'ai');assert.ok(result.scene);
 assert.deepEqual(calls,['ANALYZE','GENERATE','REVIEW']);
 kind='svg';
 const created=await(await fetch(base+'/api/videos',request)).json();assert.ok(created.id);
 let job;
 for(let i=0;i<50;i++){job=await(await fetch(base+'/api/videos/'+created.id)).json();if(job.status!=='generating')break;await sleep(100);}
 assert.equal(job.status,'ready');assert.equal(job.model,'model-GENERATE');
 assert.deepEqual(calls,['ANALYZE','GENERATE','REVIEW','ANALYZE','GENERATE','REVIEW']);
 const html=await(await fetch(base+`/api/videos/${created.id}/preview`)).text();assert.ok(html.includes('<svg'));
 console.log(JSON.stringify({offline:true,threeJs:'passed',svg:'passed',orderedCalls:calls.length,independentCredentials:true}));
}finally{
 if(child&&child.exitCode===null){const done=new Promise(resolve=>child.once('exit',resolve));child.kill();await done;}
 for(const server of servers){server.closeAllConnections();await new Promise(resolve=>server.close(resolve));}
}
