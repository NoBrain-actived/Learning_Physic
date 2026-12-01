// Real browser, existing saved project; never calls AI or mutates the project.
import assert from 'node:assert/strict';
import {mkdir,writeFile} from 'node:fs/promises';
import {join} from 'node:path';
import puppeteer from '../render/node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js';
import {root} from './config.mjs';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const browser=await puppeteer.launch({executablePath:'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true,args:['--enable-unsafe-swiftshader']});
try{
 const page=await browser.newPage(),errors=[],ai=[];await page.setViewport({width:1440,height:1000});
 page.on('pageerror',e=>errors.push(e.message));page.on('request',r=>{if(r.method()==='POST'&&r.url().endsWith('/api/analyze'))ai.push(r.url());});
 await page.goto('http://127.0.0.1:3001/?project=1795753506843-15',{waitUntil:'networkidle0'});await page.waitForFunction(()=>!document.querySelector('#play').disabled);
 const controlsVisible=async()=>page.evaluate(()=>['play','reset'].every(id=>{const r=document.getElementById(id).getBoundingClientRect();return r.width>0&&r.top>=0&&r.bottom<=innerHeight&&r.left>=0&&r.right<=innerWidth;}));
 await page.evaluate(()=>window.scrollTo(0,document.body.scrollHeight));await sleep(100);assert.equal(await controlsVisible(),true,'Play/reset must remain visible at page bottom');
 await page.$eval('#simulation',n=>n.scrollIntoView({block:'center'}));await sleep(100);assert.equal(await controlsVisible(),true);
 assert.equal(await page.$eval('.viewport-boundary',n=>getComputedStyle(n).pointerEvents),'none');
 const rect=await page.$eval('#simulation',n=>{const r=n.getBoundingClientRect();return {x:r.x,y:r.y,width:r.width,height:r.height};});
 await page.mouse.move(rect.x+rect.width*.6,Math.max(90,Math.min(800,rect.y+rect.height*.4)));
 const zoom=await page.$eval('#zoom-level',n=>n.textContent),before=await page.evaluate(()=>scrollY);await page.mouse.wheel({deltaY:350});await sleep(200);
 assert.equal(await page.$eval('#zoom-level',n=>n.textContent),zoom,'Document wheel must not zoom the camera');assert.ok(await page.evaluate(()=>scrollY)>before,'Wheel over canvas must scroll the page');
 await page.$eval('#zoom-in',n=>n.click());await sleep(80);assert.notEqual(await page.$eval('#zoom-level',n=>n.textContent),zoom);await page.$eval('#reset-view',n=>n.click());
 await page.click('#play');await page.click('#reset');await sleep(60);assert.ok(Number(await page.$eval('#time',n=>n.textContent.split(' ')[0]))<.2);
 const dir=join(root,'.lab-runtime/viewport-ux');await mkdir(dir,{recursive:true});await page.$eval('#simulation',n=>n.scrollIntoView({block:'center'}));await page.screenshot({path:join(dir,'desktop.png')});
 await page.setViewport({width:390,height:844});await page.evaluate(()=>window.scrollTo(0,document.body.scrollHeight));await sleep(120);assert.equal(await controlsVisible(),true,'Mobile dock must remain visible');assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,'Mobile page must not overflow horizontally');
 await page.screenshot({path:join(dir,'mobile.png')});assert.deepEqual(errors,[]);assert.equal(ai.length,0);await writeFile(join(dir,'verification.json'),JSON.stringify({dockTopAndBottom:true,mobileDock:true,wheelScrollsWithoutZoom:true,explicitZoom:true,boundaryGuide:true,aiCalls:0,errors},null,2));
 console.log('PASS: fixed Play/Reset desktop+mobile, document wheel without zoom, explicit zoom, visible boundary, zero AI calls.');
}finally{await browser.close();}
