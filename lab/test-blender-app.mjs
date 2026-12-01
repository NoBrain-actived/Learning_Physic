// Actual Blender MCP + offline AI fixtures. No external/paid model requests.
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {readFile,writeFile,mkdir,stat} from 'node:fs/promises';
import {join} from 'node:path';
import assert from 'node:assert/strict';
import puppeteer from '../render/node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js';
import {root,withoutCredentialEnvironment} from './config.mjs';
const scene=JSON.parse(await readFile(join(root,'render/blender-demo.json'),'utf8'));
const stages=[];let child,browser;
const mock=createServer(async(req,res)=>{
 try{
  let raw='';for await(const chunk of req)raw+=chunk;
  const body=JSON.parse(raw),role=req.url.split('/')[1];
  assert.equal(req.headers.authorization,`Bearer offline-key-${role}`);stages.push(role);
  if(role==='GENERATE')assert.ok(body.instructions.includes('dimension'));
  const reply=role==='ANALYZE'?{givens:['Chuyển động đều'],principles:['r=r0+vt'],visualPlan:['Tàu3D'],assumptions:[]}:role==='GENERATE'?scene:{approved:true,issues:[],replacement:null};
  res.writeHead(200,{'content-type':'application/json'});res.end(JSON.stringify({status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(reply)}]}]}));
 }catch(e){res.writeHead(500);res.end('Offline fixture failed');}
});
await new Promise(resolve=>mock.listen(0,'127.0.0.1',resolve));
const probe=createServer();await new Promise(resolve=>probe.listen(0,'127.0.0.1',resolve));const port=probe.address().port;await new Promise(resolve=>probe.close(resolve));
const base=`http://127.0.0.1:${port}`;
try{
 const env={...withoutCredentialEnvironment(process.env),AI_PIPELINE_ENABLED:'true',PORT:String(port),STATIC_ROOT:join(root,'web/dist')};
 for(const role of ['ANALYZE','GENERATE','REVIEW'])Object.assign(env,{[`${role}_BASE_URL`]:`http://127.0.0.1:${mock.address().port}/${role}`,[`${role}_MODEL`]:`offline-model-${role}`,[`${role}_API_KEY`]:`offline-key-${role}`,[`${role}_API_MODE`]:'responses',[`${role}_REASONING_EFFORT`]:'',[`${role}_TIMEOUT_SECONDS`]:'15'});
 child=spawn(join(root,'target/release/physics-studio-rust.exe'),[],{cwd:root,env,windowsHide:true,stdio:'ignore'});
 for(let i=0;i<50;i++){try{await fetch(base+'/api/status');break;}catch{await new Promise(r=>setTimeout(r,100));}}
 const response=await fetch(base+'/api/analyze',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({provider:'api',use3d:true,force:true,problem:'Một tàu chở hàng chuyển động thẳng đều. Minh họa trong không gian 3D.'})});
 const project=await response.json();assert.equal(response.status,200,JSON.stringify(project));
 assert.equal(project.scene.dimension,'3d');assert.deepEqual(stages,['ANALYZE','GENERATE','REVIEW']);
 const glb=await(await fetch(base+project.blender.url)).arrayBuffer();assert.equal(Buffer.from(glb).subarray(0,4).toString(),'glTF');
 browser=await puppeteer.launch({executablePath:'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true});
 const page=await browser.newPage();const errors=[];page.on('pageerror',e=>errors.push(e.message));await page.setViewport({width:1440,height:1080});
 await page.goto(base);await page.waitForFunction(()=>!document.querySelector('#demo').disabled);
 assert.equal(await page.$eval('#use-3d',e=>e.checked),false);
 await page.locator('#use-3d').click();await page.locator('#demo').click();
 await page.waitForFunction(()=>document.querySelector('#scene-source').textContent.includes('BLENDER MCP'),{timeout:90000});
 await page.waitForFunction(()=>!document.querySelector('#timeline').disabled);
 const current=JSON.parse(await page.$eval('#scene-json',e=>e.value));assert.equal(current.blender.version.split('.')[0],'5');
 await page.$eval('#play',e=>{if(e.getAttribute('aria-label')==='Tạm dừng mô phỏng')e.click();});
 await page.$eval('#timeline',e=>{e.value='0';e.dispatchEvent(new Event('input'));});await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
 const start=await(await page.$('#simulation')).screenshot();
 await page.$eval('#timeline',e=>{e.value='1000';e.dispatchEvent(new Event('input'));});await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
 const end=await(await page.$('#simulation')).screenshot();assert.notDeepEqual(start,end);
 await mkdir(join(root,'.lab-runtime/blender-qa'),{recursive:true});await page.screenshot({path:join(root,'.lab-runtime/blender-qa/app-3d.png')});
 await writeFile(join(root,'.lab-runtime/blender-qa/project.json'),JSON.stringify(project,null,2));
 if(process.argv.includes('--record')){
  const dir=join(root,'.lab-runtime/blender-qa',`record-${Date.now()}`);await mkdir(dir,{recursive:true});
  const cdp=await page.createCDPSession();await cdp.send('Page.setDownloadBehavior',{behavior:'allow',downloadPath:dir});
  await page.locator('#record-video').click();await page.waitForFunction(()=>!document.querySelector('#record-video').disabled,{timeout:30000});
  const video=join(dir,'physics-studio.webm');let size=0;for(let i=0;i<50;i++){try{size=(await stat(video)).size;if(size>1000)break;}catch{}await new Promise(r=>setTimeout(r,100));}
  assert.ok(size>1000,'3D recording should produce a WebM');console.log(JSON.stringify({recordedWebM:video,bytes:size}));
 }
 await page.locator('#use-3d').click();await page.locator('#demo').click();await page.waitForFunction(()=>document.querySelector('#scene-source').textContent.includes('HÌNH 2D'));
 assert.equal(errors.length,0,errors.join('\n'));assert.equal(stages.length,3);
 await page.goto(base+'/video');await page.waitForFunction(()=>!document.querySelector('#video-use-3d').disabled);
 const transferred='Một khối gỗ được thả nhẹ vào bể nước.';await page.locator('#video-problem').fill(transferred);await page.locator('#video-use-3d').click();
 await page.waitForFunction(()=>document.querySelector('#use-3d')?.checked===true);
 assert.equal(await page.$eval('#problem',e=>e.value),transferred);assert.equal(stages.length,3);
 console.log(JSON.stringify({actualMcp:true,blenderVersion:project.blender.version,glbBytes:glb.byteLength,threeStageCalls:stages,checkbox:true,timelineMoves:true,twoDimensionalModePreserved:true,pageErrors:errors.length}));
}finally{
 if(browser)await browser.close();
 if(child?.exitCode===null){const done=new Promise(r=>child.once('exit',r));if(process.platform==='win32'){const stop=spawn('taskkill.exe',['/PID',String(child.pid),'/T','/F'],{windowsHide:true,stdio:'ignore'});await new Promise(r=>stop.once('close',r));}else child.kill();await done;}
 mock.closeAllConnections();await new Promise(r=>mock.close(r));
}
