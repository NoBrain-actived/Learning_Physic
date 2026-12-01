import assert from 'node:assert/strict';
import {mkdir,writeFile} from 'node:fs/promises';
import puppeteer from '../render/node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js';
const base='http://127.0.0.1:3001',dir='D:/physics-studio-xingchi-lab/.lab-runtime/motion-browser';await mkdir(dir,{recursive:true});
const browser=await puppeteer.launch({executablePath:'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true,args:['--enable-unsafe-swiftshader']});
try{
 const page=await browser.newPage(),errors=[],actions=[];await page.setViewport({width:1440,height:1000});page.on('pageerror',e=>errors.push(e.message));
 page.on('request',r=>{if(r.url().endsWith('/api/story/jobs')&&r.method()==='POST')actions.push(JSON.parse(r.postData()).action);});
 await page.goto(base+'/phase2?project=qa-motion');await page.waitForSelector('#motion-json');
 assert.equal(await page.$eval('#story-renderer',n=>n.value),'motioncanvas');assert.equal(await page.$$eval('.motion-library img',n=>n.length),2);
 // Edit transforms through the same control used by teachers, no model calls.
 await page.$eval('#motion-json',n=>{const p=JSON.parse(n.value);p.scenes[0].layers[0].to.rotation=7;n.value=JSON.stringify(p,null,2);n.dispatchEvent(new Event('input',{bubbles:true}));});
 await page.click('[data-action="save-motion"]');await page.waitForFunction(()=>!document.querySelector('[data-action="preview-motion"]').disabled);
 await page.click('[data-action="preview-motion"]');
 const frame=await (await page.$('#motion-preview')).contentFrame();await frame.waitForFunction(()=>window.__motionReady,{timeout:30000});
 const state=await frame.evaluate(async()=>{await window.__seek(0);const start=window.__motionState;await window.__seek(3);return {start,end:window.__motionState,tempo:document.querySelector('audio')?.playbackRate};});
 assert.notEqual(state.start.layers[0].x,state.end.layers[0].x);assert.equal(state.end.layers[0].rotation,3.5);
 await frame.click('#motion-play');await new Promise(r=>setTimeout(r,250));await frame.click('#motion-reset');
 assert.equal(await frame.evaluate(()=>window.__motionState.time),0);
 await page.screenshot({path:dir+'/desktop.png',fullPage:true});await (await page.$('#motion-preview')).screenshot({path:dir+'/preview.png'});
 await page.setViewport({width:390,height:844});assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,'No mobile overflow');
 assert(actions.includes('save_motion'));assert(actions.includes('motion_preview'));assert(!actions.some(a=>['generate','generate_assets','plan_assets'].includes(a)));
 assert.deepEqual(errors,[]);await writeFile(dir+'/verification.json',JSON.stringify({passed:true,actions,independentMotion:state,errors},null,2));
 console.log('PASS app manifest editing, independent sprite preview/play/reset, local-only data actions, mobile.');
}finally{await browser.close();}
