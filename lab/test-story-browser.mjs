import assert from 'node:assert/strict';
import {mkdir,writeFile} from 'node:fs/promises';
import puppeteer from '../render/node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js';
const base=process.env.STORY_TEST_URL||'http://127.0.0.1:3002';
const dir=new URL('../.lab-runtime/story-browser/',import.meta.url);await mkdir(dir,{recursive:true});
const browser=await puppeteer.launch({executablePath:'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true,args:['--enable-unsafe-swiftshader']});
try{
 const page=await browser.newPage(),errors=[],paid=[];await page.setViewport({width:1600,height:1000});
 page.on('pageerror',e=>errors.push(e.message));page.on('dialog',d=>d.accept());page.on('request',r=>{if(r.url().startsWith('https://'))paid.push(r.url());});
 await page.goto(base+'/phase2');await page.waitForSelector('#story-problem');
 await page.evaluate(()=>localStorage.setItem('ps.story.project','qa-phase2'));await page.reload();await page.waitForSelector('.scene-card');
 assert.equal(await page.$$eval('.scene-card',n=>n.length),5);assert.equal(await page.$$eval('.studio-sidebar nav a',n=>n.length),5);
 await page.screenshot({path:new URL('story-desktop.png',dir).pathname.replace(/^\/([A-Za-z]:)/,'$1'),fullPage:true});
 await page.$eval('[data-field="dialogue"]',n=>{n.value='Tàu chạy 999 km/h.';n.dispatchEvent(new Event('input',{bubbles:true}));});
 await page.click('[data-action="save-script"]');await page.waitForFunction(()=>document.querySelector('#story-job.error')?.textContent.includes('số không xuất hiện'),{timeout:20000});
 await page.goto(base+'/settings');await page.waitForSelector('[data-slot]');assert.equal(await page.$$eval('[data-slot]',n=>n.length),3);
 assert.equal(await page.$$eval('input[type=password]',n=>n.every(i=>i.value==='')),true);
 await page.screenshot({path:new URL('settings-desktop.png',dir).pathname.replace(/^\/([A-Za-z]:)/,'$1'),fullPage:true});
 await page.goto(base+'/merge');await page.waitForSelector('.clip-row');
 // Remove extra fixture instances, retaining two different timeline entries with the same source file.
 for(let i=0;i<3;i++)await page.click('[data-action="remove-clip"]');
 assert.equal(await page.$$eval('.clip-row',n=>n.length),2);
 await page.select('#merge-transition','fade');await page.$eval('#merge-transition-duration',n=>{n.value='.4';n.dispatchEvent(new Event('change',{bubbles:true}));});
 await page.click('[data-action="preview-clip"]');await page.waitForFunction(()=>document.querySelector('#merge-preview')?.readyState>=2);
 assert.equal(await page.$eval('#merge-preview',n=>n.error),null);
 await page.click('[data-action="merge"]');await page.waitForSelector('a[download]',{timeout:90000});
 const output=await page.$eval('a[download]',n=>({url:n.getAttribute('href'),label:n.textContent}));assert.match(output.label,/3\.6s/);
 // Uploaded media must be probed and selectable, not silently ignored.
 await (await page.$('#clip-upload')).uploadFile('D:/physics-studio-xingchi-lab/story-projects/qa-phase2/test.mp4');
 await page.waitForFunction(()=>document.querySelectorAll('.source-clip').length===6,{timeout:30000});
 await page.screenshot({path:new URL('merge-desktop.png',dir).pathname.replace(/^\/([A-Za-z]:)/,'$1'),fullPage:true});
 for(const route of ['/phase2','/settings','/merge']){
   await page.setViewport({width:390,height:844});await page.goto(base+route);await page.waitForSelector('.story-head');
   assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,'No mobile overflow '+route);
 }
 await page.screenshot({path:new URL('mobile.png',dir).pathname.replace(/^\/([A-Za-z]:)/,'$1'),fullPage:true});
 await page.setViewport({width:1440,height:1000});await page.goto(base+'/?project=1795771919775-2');await page.waitForFunction(()=>!document.querySelector('#play').disabled,{timeout:60000});
 await page.evaluate(()=>scrollTo(0,document.body.scrollHeight));
 assert.equal(await page.$eval('#play',n=>{const r=n.getBoundingClientRect();return r.left>=0&&r.right<=innerWidth&&r.top>=0&&r.bottom<=innerHeight}),true);
 await page.click('#play');await page.click('#reset');
 await page.setViewport({width:390,height:844});await page.evaluate(()=>scrollTo(0,document.body.scrollHeight));
 assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,'Phase 1 mobile overflow');
 assert.deepEqual(errors,[]);assert.deepEqual(paid,[]);
 await writeFile(new URL('verification.json',dir),JSON.stringify({sidebar:true,slots:3,sourceGuard:true,preview:true,merge:output,upload:true,mobile:true,phase1:true,errors,externalRequests:paid},null,2));
 console.log('PASS story editor, numeric guard, 3 masked slots, actual preview/merge/upload, mobile and Phase 1; zero external requests.');
}finally{await browser.close();}
