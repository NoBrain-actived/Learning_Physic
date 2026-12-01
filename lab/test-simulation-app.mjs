// Isolated fake providers + real browser/WASM. Never uses paid credentials.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {join,resolve,sep} from 'node:path';
import {mkdir,writeFile,readFile,readdir,stat,mkdtemp,rm} from 'node:fs/promises';
import puppeteer from '../render/node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js';
import {root,withoutCredentialEnvironment} from './config.mjs';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const servers=[],calls=[];let child,browser,project,invalid=false,testRoot,problemText='Một vật khối lượng 2 kg chịu lực không đổi 2 N theo phương ngang.';
const listen=async server=>{await new Promise(r=>server.listen(0,'127.0.0.1',r));return server.address().port;};
try{
 const env={...withoutCredentialEnvironment(process.env),AI_PIPELINE_ENABLED:'true',STATIC_ROOT:join(root,'web/dist')};
 for(const stage of ['ANALYZE','GENERATE','REVIEW']){
  const server=createServer(async(req,res)=>{try{
   let raw='';for await(const c of req)raw+=c;const body=JSON.parse(raw);calls.push(stage);
   assert.equal(req.headers.authorization,`Bearer fake-${stage}`);assert.equal(req.url,'/responses');
   if(stage==='GENERATE')assert.ok(body.instructions.includes('INTERACTIVE MODE'));
   if(stage==='ANALYZE')assert.equal(body.max_output_tokens,16384);
   const candidate=structuredClone(project);if(invalid==='null'&&candidate)candidate.simulation=null;else if(invalid&&candidate)candidate.simulation.quantities[0].value=20;
   const value=stage==='ANALYZE'?{givens:[],principles:[],visualPlan:[],assumptions:[]}:stage==='REVIEW'?{approved:true,issues:[],replacement:null}:candidate;
   res.writeHead(200,{'content-type':'application/json'});res.end(JSON.stringify({status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(value)}]}]}));
  }catch(e){res.writeHead(500);res.end(String(e));}});servers.push(server);
  Object.assign(env,{[`${stage}_BASE_URL`]:`http://127.0.0.1:${await listen(server)}`,[`${stage}_MODEL`]:'fake-model',[`${stage}_API_KEY`]:`fake-${stage}`,[`${stage}_API_MODE`]:'responses',[`${stage}_REASONING_EFFORT`]:'',[`${stage}_TIMEOUT_SECONDS`]:'15'});
 }
 const probe=createServer(),port=await listen(probe);await new Promise(r=>probe.close(r));env.PORT=String(port);
 testRoot=await mkdtemp(join(root,'.lab-runtime/simulation-test-'));
 child=spawn(process.env.PHYSICS_TEST_BIN??join(root,'target/release/physics-studio-rust.exe'),[],{cwd:testRoot,env,windowsHide:true,stdio:'ignore'});
 const base=`http://127.0.0.1:${port}`;
 for(let i=0;i<70;i++){try{if((await fetch(base+'/api/status')).ok)break;}catch{}await sleep(100);}
 browser=await puppeteer.launch({executablePath:'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true,args:['--enable-unsafe-swiftshader','--no-sandbox']});
 const page=await browser.newPage();await page.setViewport({width:1440,height:1100});const errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.goto(base,{waitUntil:'networkidle0'});await page.waitForFunction(()=>!document.querySelector('#demo-force').disabled);
 assert.match(await page.$eval('#interaction-status',n=>n.textContent),/chưa có mô hình tương tác/);
 await page.click('#interaction-action');assert.equal(await page.$eval('#use-interactive',n=>n.checked),true);assert.equal(calls.length,0,'enable action must not spend API tokens');
 await page.setRequestInterception(true);let sent;
 const intercept=async r=>{if(r.url().endsWith('/api/analyze')){sent=JSON.parse(r.postData());await r.respond({status:502,contentType:'application/json',body:JSON.stringify({error:'Offline conversion request checked'})});}else await r.continue();};page.on('request',intercept);
 await page.$eval('#problem',n=>{n.value='Một vật 2 kg chịu lực 2 N theo phương ngang.';n.dispatchEvent(new Event('input'));});await page.$eval('#problem-form',n=>n.requestSubmit());await page.waitForFunction(()=>document.querySelector('#run-status').textContent.includes('Offline conversion request checked'));
 assert.equal(sent.interactive,true);assert.equal(sent.force,true,'conversion must bypass animation cache');page.off('request',intercept);await page.setRequestInterception(false);

 await page.click('#demo-force');await page.waitForFunction(()=>!document.querySelector('#simulation-panel').hidden);
 project=await page.$eval('#scene-json',n=>JSON.parse(n.value));
 const begin=async()=>{await page.$eval('#simulation-panel',n=>n.open=true);await page.click('#simulation-content input[type=checkbox]');await page.click('#simulation-content button');await page.waitForSelector('output[data-body=ball]',{timeout:10000}).catch(async e=>{console.error(await page.$eval('#toast',n=>n.textContent),errors);throw e;});await page.click('#play');};
 const seek=async value=>{await page.$eval('#timeline',(n,value)=>{n.value=String(value);n.dispatchEvent(new Event('input',{bubbles:true}));},value);await sleep(90);};
 const read=async()=>page.$eval('output[data-body=ball]',n=>n.textContent);
 const x=async()=>Number((await read()).match(/x=([\d.-]+)/)[1]);
 await begin();assert.match(await page.$eval('#interaction-status',n=>n.textContent),/Đang bật tương tác/);await seek(200);assert.ok(Math.abs(await x()+3.5)<0.03,await read());
 await page.$eval('input[aria-label="Khối lượng"]',n=>{n.value='4';n.dispatchEvent(new Event('change',{bubbles:true}));});
 await seek(400);assert.ok(Math.abs(await x()+2.25)<0.05,await read());
 await page.click('#reset');await sleep(60);assert.ok(Math.abs(await x()+4)<0.001);
 await page.$eval('#simulation',n=>n.scrollIntoView({block:'center'}));
 const point=await page.$eval('#simulation',n=>{const r=n.getBoundingClientRect(),w=Math.max(18*1.1,11*1.1*r.width/r.height),h=w/(r.width/r.height);return {x:r.left+r.width/2+(-4-3)/w*r.width,y:r.top+r.height/2+(0.5-0)/h*r.height};});
 await page.mouse.move(point.x,point.y);await page.mouse.down();await sleep(80);assert.ok((await read()).includes('ĐANG GIỮ'),await read());
 await page.$eval('#play',n=>n.click());await sleep(220);assert.ok(Math.abs(await x()+4)<0.002,await read());
 await page.mouse.up();await sleep(180);assert.ok(!(await read()).includes('ĐANG GIỮ'));await page.click('#play');
 assert.equal(calls.length,0,'local experiments must not call AI');
 if(process.argv.includes('--record')){const downloads=join(root,'.lab-runtime/simulation-qa/video-'+Date.now());await mkdir(downloads,{recursive:true});const cdp=await page.createCDPSession();await cdp.send('Browser.setDownloadBehavior',{behavior:'allow',downloadPath:downloads});await page.click('#record-video');let found;for(let i=0;i<90;i++){const names=await readdir(downloads);found=names.find(n=>n.endsWith('.webm'));if(found)break;await sleep(100);}assert.ok(found,'WebM download missing');assert.ok((await stat(join(downloads,found))).size>10000);console.log('WebM: '+join(downloads,found));await cdp.detach();}

 await page.$eval('#demo-rope',n=>n.click());await page.waitForFunction(()=>document.querySelector('#scene-title').textContent.includes('dây'),{timeout:5000}).catch(async e=>{console.error('ROPE:',await page.$eval('#run-status',n=>n.textContent),await page.$eval('#scene-title',n=>n.textContent),errors);throw e;});
 await begin();await page.click('#reset');
 await page.click('#simulation-content input[type=checkbox]');await seek(83);const noGravity=await read();assert.ok(noGravity.includes('y=0.764'),noGravity);
 const dir=join(root,'.lab-runtime/simulation-qa');await mkdir(dir,{recursive:true});await page.$eval('#simulation',n=>n.scrollIntoView({block:'center'}));await sleep(200);await page.screenshot({path:join(dir,'rope.png')});
 assert.equal(calls.length,0);
 project.simulation.quantities[0].source={kind:'given',quote:'2 kg'};project.simulation.quantities[1].source={kind:'given',quote:'2 N'};
 const request=(force=true)=>fetch(base+'/api/analyze',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({provider:'api',problem:problemText,interactive:true,force})});
 let result=await request(),data=await result.json();assert.equal(result.status,200,JSON.stringify(data));assert.ok(data.simulation);assert.deepEqual(calls,['ANALYZE','GENERATE','REVIEW']);
 const savedPath=join(testRoot,'projects',data.projectId+'.json'),saved=JSON.parse(await readFile(savedPath,'utf8'));saved.response.simulation=null;saved.response.warnings=['Legacy animation cache without a solver'];await writeFile(savedPath,JSON.stringify(saved));
 result=await request(false);data=await result.json();assert.equal(result.status,200,JSON.stringify(data));assert.ok(data.simulation,'interactive mode must skip legacy null cache');assert.equal(data.cached,undefined);assert.equal(calls.length,6,'invalid cache must cause fresh pipeline work');
 result=await request(false);data=await result.json();assert.equal(data.cached,true);assert.equal(calls.length,6,'valid interactive cache must save tokens');
 invalid=true;result=await request();data=await result.json();assert.equal(result.status,502,JSON.stringify(data));assert.ok(data.error.includes('SimulationSpec'));assert.equal(calls.length,9,'review approval must not bypass provenance');
 invalid='null';result=await request();data=await result.json();assert.equal(result.status,502,JSON.stringify(data));assert.match(data.error,/tương tác|interactive/);assert.equal(calls.length,12);
 // Observation guide must pause a departing body, without turning into a collider.
 const departing=structuredClone(project);departing.title='Kiểm tra ra khỏi vùng quan sát';departing.scene.bounds={xMin:-1,xMax:1,yMin:-1,yMax:1,zMin:-1,zMax:1};departing.scene.entities[0].position={x:0,y:0,z:0};
 const savedBoundary=await(await fetch(base+'/api/projects',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({response:departing,problem:'Một vật khối lượng 2 kg chịu lực không đổi 2 N theo phương ngang.'})})).json();assert.ok(savedBoundary.projectId);
 await page.goto(base+'/?project='+savedBoundary.projectId,{waitUntil:'networkidle0'});await page.waitForFunction(()=>!document.querySelector('#simulation-panel').hidden);await begin();await page.$eval('#play',n=>n.click());await page.waitForFunction(()=>document.querySelector('#run-status').textContent.includes('ra khỏi vùng quan sát'),{timeout:6000});assert.equal(await page.$eval('#play',n=>n.getAttribute('aria-label')),'Phát mô phỏng');assert.equal(calls.length,12,'observation auto-pause must not call AI');
 const chemistry=await fetch(base+'/api/analyze',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({provider:'api',problem:'Trộn baking soda với giấm để tạo khí trong phản ứng hóa học.',interactive:true,use3d:true})});assert.equal(chemistry.status,422);assert.match((await chemistry.json()).error,/phản ứng|hóa học/);assert.equal(calls.length,12,'unsupported reaction preflight must not call any AI stage');
 const hydro=JSON.parse(await readFile(join(root,'examples/buoyancy-wood.json'),'utf8'));project=hydro.response;problemText=hydro.problem;invalid=false;project.scene.dimension='2d';project.scene.entities=project.scene.entities.filter(e=>e.id!=='back');for(const e of project.scene.entities){delete e.dimensions;e.position.z=0;}project.simulation.bodies=project.simulation.bodies.filter(b=>b.entityId!=='back');project.simulation.bodies.find(b=>b.entityId==='wood').depth='physicalDepth';project.simulation.quantities.push({id:'physicalDepth',label:'Độ sâu vật',value:.2,unit:'m',source:{kind:'given',quote:'20 cm'}});
 result=await request();data=await result.json();assert.equal(result.status,200,JSON.stringify(data));assert.equal(data.simulation.fluids[0].density,'rhoWater');assert.equal(calls.length,15,'hydrostatic graph passes all three existing stages');
 assert.deepEqual(errors,[]);
 await writeFile(join(dir,'result.json'),JSON.stringify({realBrowser:true,freeExperiments:true,forceAndMass:true,pointerHold:true,ropeGravity:true,provenanceRejectsReviewerApproval:true,paidApiCalls:0,errors},null,2));
 console.log('PASS: real WASM/browser force, mass, pointer hold, rope/gravity, zero AI interaction calls, fake pipeline provenance rejection.');
}finally{
 await browser?.close();if(child&&child.exitCode===null){const done=new Promise(r=>child.once('exit',r));child.kill();await done;}
 if(testRoot&&resolve(testRoot).startsWith(resolve(root,'.lab-runtime')+sep))await rm(testRoot,{recursive:true,force:true});
 for(const server of servers){server.closeAllConnections();await new Promise(r=>server.close(r));}
}
