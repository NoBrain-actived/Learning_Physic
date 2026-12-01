import assert from 'node:assert/strict';
import {mkdir,writeFile,readFile} from 'node:fs/promises';
import puppeteer from '../render/node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js';
const dir='D:/physics-studio-xingchi-lab/.lab-runtime/motion-final';await mkdir(dir,{recursive:true});
const browser=await puppeteer.launch({executablePath:'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true});
try{
 const page=await browser.newPage(),errors=[];page.on('pageerror',e=>errors.push(e.message));await page.setViewport({width:1440,height:1000});
 await page.goto('http://127.0.0.1:3001/phase2?project=motion-local-ship-demo');await page.waitForSelector('.finished-film',{timeout:30000});
 await page.waitForFunction(()=>document.querySelector('.finished-film').readyState>=2);
 assert.equal(await page.$eval('.finished-film',v=>v.error),null);assert.equal(await page.$eval('.finished-film',v=>Math.round(v.duration)),30);
 await page.$eval('.finished-film',v=>{v.scrollIntoView({block:'center'});return v.play();});await page.waitForFunction(()=>document.querySelector('.finished-film').currentTime>.1,{timeout:15000});await page.$eval('.finished-film',v=>v.pause());
 await page.click('[data-action="preview-motion"]');const frame=await (await page.$('#motion-preview')).contentFrame();await frame.waitForFunction(()=>window.__motionReady,{timeout:30000});
 const root='D:/physics-studio-xingchi-lab/story-projects/motion-local-ship-demo';const project=JSON.parse(await readFile(root+'/project.json','utf8'));
 const payload=JSON.parse(await readFile(root+'/motion-'+project.assets.s3.video.hash+'.json','utf8'));
 await frame.evaluate(p=>window.__motionLoad(p),payload);await frame.evaluate(()=>window.__seek(2));
 const bounds=await frame.evaluate(()=>window.__motionState);
 for(const l of bounds.layers){const r=l.rotation*Math.PI/180,ey=(Math.abs(l.width*Math.sin(r))+Math.abs(l.height*Math.cos(r)))/2;assert(l.y+ey+payload.height/2+8<=payload.captionTop,'Whole sprite clears long caption');}
 await (await page.$('#motion-preview')).screenshot({path:dir+'/preview.png'});
 assert.equal(await page.$$eval('.motion-library img',n=>n.length)>=2,true);assert.deepEqual(errors,[]);
 await writeFile(dir+'/verification.json',JSON.stringify({project:'motion-local-ship-demo',actualMp4Playback:true,preview:true,errors},null,2));console.log('PASS real local artwork + narrated Motion Canvas MP4 in app.');
}finally{await browser.close();}
