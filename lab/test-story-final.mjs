import assert from 'node:assert/strict';
import {readFile,writeFile,readdir,stat,mkdir} from 'node:fs/promises';
import {execFileSync} from 'node:child_process';
import puppeteer from '../render/node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js';
const root='D:/physics-studio-xingchi-lab',base='http://127.0.0.1:3001';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
async function call(action,payload={}){
 const r=await fetch(base+'/api/story/jobs',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({action,...payload})});assert.equal(r.status,200);const {id}=await r.json();
 for(let i=0;i<600;i++){const p=await (await fetch(base+'/api/story/jobs/'+id)).json();if(p.status==='error')throw new Error(p.message);if(p.status==='done')return p.result;await sleep(1000);}throw new Error('Timeout '+action);
}
let evidence;
for(let i=0;i<1200;i++){try{evidence=JSON.parse(await readFile(root+'/.lab-runtime/story-local-qa.json','utf8'));if(evidence.export)break;}catch{}await sleep(1000);}
assert.ok(evidence?.export,'Local full pipeline must finish before final QA');
const info=await call('inspect');assert.ok(Object.values(info.settings).every(s=>s.mode==='local'),'Never call paid providers during QA');
let p=await call('load',{projectId:evidence.projectId});assert.equal(p.story.scenes.length,5);assert.ok(p.story.scenes.every(s=>p.assets[s.id]?.image&&p.assets[s.id]?.voice));
const before={};for(const name of await readdir(root+'/story-projects/'+p.id))if(/^image-.*\.png$/.test(name))before[name]=(await stat(root+'/story-projects/'+p.id+'/'+name)).mtimeMs;
// An explicit editorial correction: preserve the givens and remove ambiguous timing wording, no new model call.
p.story.title='Chuyến tàu tăng tốc';p.story.scenes[2].dialogue='Trong 100 giây, chúng ta cùng quan sát sự thay đổi vận tốc của con tàu nhé!';
p=await call('save',{projectId:p.id,story:p.story});
p=await call('generate',{projectId:p.id,stage:'all'});assert.equal(p.exports.length,1,'Generate-all must automatically assemble the film');
assert.ok(p.story.scenes.every(s=>p.assets[s.id]?.video),'A resumed run must restore all cached clips');
for(const [name,mtime] of Object.entries(before))assert.equal((await stat(root+'/story-projects/'+p.id+'/'+name)).mtimeMs,mtime,'Unchanged storyboard images must stay cached');
const out=p.exports[0];const path=root+'/story-projects/'+p.id+'/'+out.file;
const probe=JSON.parse(execFileSync('ffprobe',['-v','error','-show_streams','-show_format','-of','json',path],{encoding:'utf8'}));
assert.ok(Math.abs(Number(probe.format.duration)-30)<.12);assert.ok(probe.streams.some(s=>s.codec_name==='h264'));assert.ok(probe.streams.some(s=>s.codec_name==='aac'));
const browser=await puppeteer.launch({executablePath:'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true,args:['--enable-unsafe-swiftshader']});
try{
 const page=await browser.newPage(),errors=[],external=[];page.on('pageerror',e=>errors.push(e.message));page.on('request',r=>{if(r.url().startsWith('https://'))external.push(r.url());});
 await page.setViewport({width:1600,height:1000});await page.goto(base+'/phase2?project='+p.id);await page.waitForSelector('.finished-film',{timeout:30000});
 await page.waitForFunction(()=>document.querySelector('.finished-film').readyState>=2,{timeout:30000});
 await page.$eval('.finished-film',v=>{v.muted=true;return v.play();});await page.waitForFunction(()=>document.querySelector('.finished-film').currentTime>.3);await page.$eval('.finished-film',v=>v.pause());
 assert.equal(await page.$$eval('.scene-card',n=>n.length),5);assert.deepEqual(errors,[]);assert.deepEqual(external,[]);
 await mkdir(root+'/.lab-runtime/story-final',{recursive:true});await page.screenshot({path:root+'/.lab-runtime/story-final/desktop.png'});
 await page.setViewport({width:390,height:844});await page.reload();await page.waitForSelector('.finished-film');assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
 await page.screenshot({path:root+'/.lab-runtime/story-final/mobile.png',fullPage:true});
 await writeFile(root+'/.lab-runtime/story-final/verification.json',JSON.stringify({projectId:p.id,video:path,duration:Number(probe.format.duration),codecs:probe.streams.map(s=>s.codec_name),dimensions:probe.streams.filter(s=>s.codec_type==='video').map(s=>[s.width,s.height]),localOnly:true,editorialCorrection:true,imagesReused:true,autoAssembly:true,playback:true,mobile:true,errors},null,2));
 console.log(JSON.stringify({projectId:p.id,video:path,duration:probe.format.duration,localOnly:true,autoAssembly:true,playback:true}));
}finally{await browser.close();}
