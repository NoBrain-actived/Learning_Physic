// Test the repaired real Blender project against the running app. No AI calls.
import assert from 'node:assert/strict';
import {readFile,writeFile} from 'node:fs/promises';
import {join} from 'node:path';
import puppeteer from '../render/node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js';
import * as THREE from '../web/node_modules/three/build/three.module.js';
import {root} from './config.mjs';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const project=JSON.parse(await readFile(join(root,'.lab-runtime/incline-fix/project.json'),'utf8'));
const browser=await puppeteer.launch({executablePath:'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true,args:['--enable-unsafe-swiftshader']});
try{
 const page=await browser.newPage();await page.setViewport({width:1440,height:1080});const errors=[],aiCalls=[];
 page.on('pageerror',e=>errors.push(e.message));page.on('request',r=>{if(r.method()==='POST'&&r.url().endsWith('/api/analyze'))aiCalls.push(r.url());});
 await page.goto(`http://127.0.0.1:3001/?project=${project.projectId}`,{waitUntil:'networkidle0'});
 await page.waitForFunction(()=>document.querySelector('#scene-title').textContent.includes('thí nghiệm tương tác'));
 await page.click('#simulation-content input[type=checkbox]');await page.click('#simulation-content button');await page.waitForSelector('output[data-body=khoi]');
 await page.$eval('#play',n=>n.click());await page.$eval('#reset',n=>n.click());
 const state=async()=>{const text=await page.$eval('output[data-body=khoi]',n=>n.textContent);return {text,x:Number(text.match(/x=([\d.-]+)/)[1]),y:Number(text.match(/y=([\d.-]+)/)[1]),v:Number(text.match(/v=([\d.-]+)/)[1])};};
 await page.$eval('#timeline',n=>{n.value='1000';n.dispatchEvent(new Event('input'));});await sleep(100);
 const at3=await state(),expected=10*(.5-.2*Math.sqrt(3)/2)*3;assert.ok(Math.abs(at3.v-expected)<.18,JSON.stringify({at3,expected}));
 await page.$eval('#reset',n=>n.click());await sleep(100);
 await page.$eval('#simulation',n=>n.scrollIntoView({block:'center'}));await sleep(100);
 const rect=await page.$eval('#simulation',n=>{const r=n.getBoundingClientRect();return {x:r.x,y:r.y,width:r.width,height:r.height};});
 const b=project.scene.bounds,aspect=rect.width/rect.height,d=Math.hypot(b.xMax-b.xMin,b.yMax-b.yMin,b.zMax-b.zMin),h=Math.max(d*1.05,d*1.05/aspect),w=h*aspect;
 const center=new THREE.Vector3((b.xMax+b.xMin)/2,(b.yMax+b.yMin)/2,(b.zMax+b.zMin)/2),distance=Math.max(10,d*3),camera=new THREE.OrthographicCamera(-w/2,w/2,h/2,-h/2,.01,10000);
 camera.position.copy(center).add(new THREE.Vector3(distance*.5,distance*.3,distance));camera.lookAt(center);camera.updateMatrixWorld();
 const initial=await state(),p=new THREE.Vector3(initial.x,initial.y,0).project(camera);
 await page.mouse.move(rect.x+(p.x+1)/2*rect.width,rect.y+(1-p.y)/2*rect.height);await page.mouse.down();await sleep(60);assert.match((await state()).text,/ĐANG GIỮ/);
 await page.$eval('#play',n=>n.click());await sleep(250);const held=await state();assert.ok(Math.abs(held.x-initial.x)<.002&&Math.abs(held.y-initial.y)<.002);
 await page.mouse.up();await sleep(250);const released=await state();assert.ok(released.v>.1,released.text);await page.$eval('#play',n=>n.click());
 await page.$eval('#reset',n=>n.click());await page.$eval('input[data-gravity]',n=>{n.checked=false;n.dispatchEvent(new Event('change'));});await page.$eval('#timeline',n=>{n.value='333';n.dispatchEvent(new Event('input'));});await sleep(100);assert.ok((await state()).v<.02);
 await page.$eval('#reset',n=>n.click());await page.$eval('input[data-quantity=mu]',n=>{n.value='0';n.dispatchEvent(new Event('change'));});await page.$eval('#timeline',n=>{n.value='333';n.dispatchEvent(new Event('input'));});await sleep(100);const noFriction=await state();assert.ok(Math.abs(noFriction.v-5)<.08,noFriction.text);
 // Real support controls: retain scene graph, rotate through kinematics and replay.
 await page.$eval('#reset',n=>n.click());
 await page.$eval('input[data-support=doc][data-pose=rotation][data-axis=z]',n=>{n.value='30';n.dispatchEvent(new Event('change'));});
 await page.$eval('#play',n=>n.click()); // pose edit resumes playback; pause for a deterministic seek
 await page.$eval('#timeline',n=>{n.value='667';n.dispatchEvent(new Event('input'));});await sleep(100);
 const supportText=await page.$eval('output[data-body=doc]',n=>n.textContent);assert.match(supportText,/góc Z=0.524 rad/);
 // At 4 seconds the experiment must no longer wrap back to t=1.
 await page.$eval('#timeline',n=>{n.value='1333';n.dispatchEvent(new Event('input'));});await sleep(100);assert.ok(Number(await page.$eval('#time',n=>n.textContent.split(' ')[0]))>3.9);
 await page.$eval('#reset',n=>n.click());await sleep(100);assert.match(await page.$eval('output[data-body=doc]',n=>n.textContent),/góc Z=-0.524 rad/);
 // Pick the real GLB support, then Shift-drag to rotate it through the pointer path.
 await page.$eval('#simulation',n=>n.scrollIntoView({block:'center'}));await sleep(100);
 const rr=await page.$eval('#simulation',n=>{const r=n.getBoundingClientRect();return {x:r.x,y:r.y,width:r.width,height:r.height};});
 const aa=rr.width/rr.height,hh=Math.max(d*1.05,d*1.05/aa);camera.left=-hh*aa/2;camera.right=hh*aa/2;camera.top=hh/2;camera.bottom=-hh/2;camera.updateProjectionMatrix();
 const supportPoint=new THREE.Vector3(0,5,0).project(camera),sx=rr.x+(supportPoint.x+1)/2*rr.width,sy=rr.y+(1-supportPoint.y)/2*rr.height;
 await page.keyboard.down('Shift');await page.mouse.move(sx,sy);await page.mouse.down();await sleep(80);assert.match(await page.$eval('output[data-body=doc]',n=>n.textContent),/ĐANG GIỮ/);await page.mouse.move(sx+50,sy,{steps:8});await sleep(100);
 assert.ok(Number(await page.$eval('input[data-support=doc][data-pose=rotation][data-axis=z]',n=>n.value))>-5);
 await page.mouse.up();await page.keyboard.up('Shift');await page.$eval('#play',n=>n.click());
 assert.equal(aiCalls.length,0);assert.deepEqual(errors,[]);
 await page.screenshot({path:join(root,'.lab-runtime/incline-fix/browser.png')});
 await writeFile(join(root,'.lab-runtime/incline-fix/verification.json'),JSON.stringify({projectId:project.projectId,realBlender:true,at3Seconds:at3,analyticVelocity:expected,held,released,gravityOff:true,noFriction,supportRotation:true,supportShiftDrag:true,noLoop:true,aiCalls:0,errors},null,2));
 console.log(JSON.stringify({projectId:project.projectId,actualVelocityAt3s:at3.v,expectedVelocity:expected,pointerHold:true,release:true,gravityOff:true,aiCalls:0}));
}finally{await browser.close();}
