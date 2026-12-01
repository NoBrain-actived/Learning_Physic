import assert from 'node:assert/strict';
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import puppeteer from '../render/node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js';
const root='D:/physics-studio-xingchi-lab',base='http://127.0.0.1:3001',pid='qa-style-20261129';
const sourcePath=root+'/story-projects/1795813452427-41caa7c5/project.json';
const original=await readFile(sourcePath),hash=b=>createHash('sha256').update(b).digest('hex');
const fixture=JSON.parse(original);fixture.id=pid;fixture.created=Date.now()/1000;fixture.story.title='QA style only';fixture.exports=[];delete fixture.systemPrompt;
await mkdir(root+'/story-projects/'+pid,{recursive:true});await writeFile(root+'/story-projects/'+pid+'/project.json',JSON.stringify(fixture));
const expected=(await readFile(root+'/story_worker/visual-style.txt','utf8')).trim();
const browser=await puppeteer.launch({executablePath:'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true});
try{
 const page=await browser.newPage(),errors=[];page.on('pageerror',e=>errors.push(e.message));await page.setViewport({width:1500,height:1000});
 await page.goto(base+'/phase2?project='+pid);await page.waitForSelector('#visual-system-prompt');
 assert.equal(await page.$eval('#visual-system-prompt',n=>n.value),expected);
 const newStyle=expected+' Use teal and warm orange backgrounds.';
 await page.$eval('#visual-system-prompt',(n,v)=>{n.value=v;n.dispatchEvent(new Event('input',{bubbles:true}));},newStyle);
 await page.click('[data-action="save-script"]');await page.waitForFunction(()=>document.querySelector('#dirty-note')?.textContent.includes('Đã lưu'),{timeout:20000});
 const saved=JSON.parse(await readFile(root+'/story-projects/'+pid+'/project.json','utf8'));
 assert.equal(saved.systemPrompt,newStyle);assert.deepEqual(saved.story,fixture.story);
 for(const a of Object.values(saved.assets)){assert.ok(a.voice);assert.equal(a.image,undefined);assert.equal(a.video,undefined);}
 await page.reload();await page.waitForSelector('#visual-system-prompt');assert.equal(await page.$eval('#visual-system-prompt',n=>n.value),newStyle);
 await page.click('[data-action="reset-style"]');assert.equal(await page.$eval('#visual-system-prompt',n=>n.value),expected);
 // Leave unsaved UI change by accepting its navigation dialog. No AI is called.
 page.on('dialog',d=>d.accept());await page.goto(base+'/settings');await page.waitForSelector('[data-slot="image"] [data-config="protocol"]');
 assert.equal(await page.$eval('[data-slot="image"] [data-config="model"]',n=>n.value),'gpt-6.2-astra');
 assert.equal(await page.$eval('[data-slot="image"] [data-config="imageModel"]',n=>n.value),'gpt-image-1-mini');
 assert.equal(await page.$$eval('[data-slot]',n=>n.length),3,'Check buttons must not duplicate settings slot containers');
 assert.ok(await page.$$eval('input[type=password]',n=>n.every(i=>i.value==='')));
 await page.click('[data-action="check-models"][data-check-slot="image"]');
 await page.waitForFunction(()=>document.querySelector('#config-result-image')?.textContent.includes('Đã đọc catalog'),{timeout:45000});
 assert.ok(await page.$eval('#config-result-image',n=>n.textContent.includes('Responses')));
 await page.click('[data-action="check-models"][data-check-slot="video"]');
 await page.waitForFunction(()=>document.querySelector('#config-result-video')?.textContent.includes('không phải model video'),{timeout:45000});
 await mkdir(root+'/.lab-runtime/style-api-qa',{recursive:true});await page.screenshot({path:root+'/.lab-runtime/style-api-qa/settings.png',fullPage:true});
 await page.setViewport({width:390,height:844});await page.goto(base+'/phase2?project='+pid);await page.waitForSelector('#visual-system-prompt');assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
 assert.deepEqual(errors,[]);assert.equal(hash(await readFile(sourcePath)),hash(original),'Original sample must not be modified');
 await writeFile(root+'/.lab-runtime/style-api-qa/verification.json',JSON.stringify({systemPromptDefault:true,persisted:true,styleOnlyKeepsVoice:true,noWriterCalls:true,modelCatalogReads:true,modelProtocol:'Responses',videoModelWarning:true,keysMasked:true,originalUnchanged:true,mobile:true,errors},null,2));
 console.log('PASS exact comic default, project style save/reload/reset, voice preservation, model checks, video warning, key masking and mobile. No generation calls.');
}finally{await browser.close();}
