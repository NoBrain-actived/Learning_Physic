import assert from 'node:assert/strict';
import {mkdir,writeFile,readFile} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import puppeteer from '../render/node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js';
const root='D:/physics-studio-xingchi-lab',base='http://127.0.0.1:3001',dir=root+'/.lab-runtime/director-browser';await mkdir(dir,{recursive:true});
const fileHash=async path=>createHash('sha256').update(await readFile(path)).digest('hex');const before=await fileHash(root+'/.phase2-settings.json');
const browser=await puppeteer.launch({executablePath:'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true});
try{
 const page=await browser.newPage(),errors=[],captured=[];page.on('pageerror',e=>errors.push(e.message));await page.setViewport({width:1440,height:1000});await page.goto(base+'/settings#slot-writer');await page.waitForSelector('[data-slot=writer]');
 assert.equal(await page.$$eval('[data-slot]',n=>n.length),4);assert.equal(await page.$$eval('input[type=password]',n=>n.every(e=>!e.value)),true);
 let result;
 await page.setRequestInterception(true);page.on('request',async r=>{
   if(r.url()===base+'/api/story/jobs'&&r.method()==='POST'){
     const data=JSON.parse(r.postData());if(data.action==='settings'){
       captured.push(data);result=Object.fromEntries(Object.entries(data.settings).map(([k,v])=>{const {key,actorAuthorization,...safe}=v;return [k,{...safe,hasKey:!!key,hasActorAuthorization:!!actorAuthorization}]}));
       return r.respond({status:200,contentType:'application/json',body:'{"id":"ui-writer-fixture"}'});
     }
   }
   if(r.url()===base+'/api/story/jobs/ui-writer-fixture')return r.respond({status:200,contentType:'application/json',body:JSON.stringify({status:'done',result})});
   if(!r.url().startsWith(base)&&!r.url().startsWith('data:'))throw Error('Unexpected external browser request');
   return r.continue();
 });
 await page.select('[data-slot=writer] [data-config=mode]','api');await page.type('[data-slot=writer] [data-config=url]','http://127.0.0.1:9999/v1');await page.type('[data-slot=writer] [data-config=model]','qa-writer');await page.type('[data-slot=writer] [data-config=key]','fake-writer-secret');
 await page.$eval('[data-slot=writer] [data-config=systemPrompt]',n=>{n.value='Một mạch kể liên tục, có biến chuyển và câu hỏi.'});
 await page.click('[data-action=save-settings]');await page.waitForFunction(()=>document.querySelector('[data-slot=writer] [data-config=key]').placeholder.includes('Đã lưu'));
 assert.equal(captured.length,1);assert.equal(captured[0].settings.writer.model,'qa-writer');assert(captured[0].settings.writer.systemPrompt.includes('liên tục'));assert.equal(await page.$eval('[data-slot=writer] [data-config=key]',n=>n.value),'');
 assert.equal(await page.evaluate(()=>JSON.stringify(localStorage).includes('fake-writer-secret')),false);await page.screenshot({path:dir+'/writer-settings.png',fullPage:true});
 await page.goto(base+'/phase2?project=qa-directed');await page.waitForSelector('.director-shots article');assert.equal(await page.$$eval('.director-shots article',n=>n.length),5);
 await page.$eval('[data-camera="to.zoom"]',n=>{n.value='1.13';n.dispatchEvent(new Event('input',{bubbles:true}));});await page.click('[data-action=save-script]');await page.waitForFunction(()=>!document.querySelector('[data-action=preview-motion]').disabled);
 await page.click('[data-action=preview-motion]');const frame=await (await page.$('#motion-preview')).contentFrame();await frame.waitForFunction(()=>window.__motionReady,{timeout:30000});
 const state=await frame.evaluate(async()=>{await window.__seek(0);const first=window.__motionState;await window.__seek(3);const middle=window.__motionState;await window.__seek(5);await window.__seek(3);return {first,middle,repeated:window.__motionState};});
 assert.equal(state.first.layers[0].opacity,0);assert(state.middle.camera.zoom>1);assert(state.middle.layers[0].opacity>.9);assert.notEqual(state.first.layers[0].x,state.middle.layers[0].x);assert.deepEqual(state.middle,state.repeated);
 await (await page.$('#motion-preview')).screenshot({path:dir+'/animation-fixture.png'});
 await page.setViewport({width:390,height:844});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
 assert.deepEqual(errors,[]);assert.equal(await fileHash(root+'/.phase2-settings.json'),before,'Live provider config untouched');
 await writeFile(dir+'/verification.json',JSON.stringify({slots:4,writerForm:true,maskedKeys:true,noLiveConfigWrites:true,directedShots:5,cameraAndKeyframes:state,mobile:true,errors},null,2));console.log('PASS four slots, writer config form, storyboard edit, timed keyframes/camera/parallax, seek repeatability, no live config writes.');
}finally{await browser.close();}
