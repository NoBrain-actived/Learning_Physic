import assert from 'node:assert/strict';
import {writeFile,readFile,mkdir,unlink} from 'node:fs/promises';
import {execFileSync} from 'node:child_process';
const base=process.env.STORY_TEST_URL||'http://127.0.0.1:3001';
const root='D:/physics-studio-xingchi-lab';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const request=async(action,body={})=>{const r=await fetch(base+'/api/story/jobs',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({action,...body})});assert.equal(r.status,200);return (await r.json()).id;};
const poll=async id=>{for(let i=0;i<120;i++){const p=await (await fetch(base+'/api/story/jobs/'+id)).json();if(p.status!=='running')return p;await sleep(500);}throw new Error('job timeout');};
const denied=await fetch(base+'/api/story/jobs',{method:'POST',headers:{'Content-Type':'application/json',Origin:'https://evil.example'},body:'{"action":"inspect"}'});assert.equal(denied.status,403);
for(const suffix of ['project.json','writer.log','script-raw.txt'])assert.equal((await fetch(base+'/story-media/qa-phase2/'+suffix)).status,404);
assert.equal((await fetch(base+'/story-media/qa-phase2/test.mp4',{headers:{Range:'bytes=0-100'}})).status,206);
const inspect=await poll(await request('inspect'));assert.equal(inspect.status,'done');assert.equal(inspect.result.local.image,true);assert.equal(inspect.result.local.voice,true);assert.ok(!JSON.stringify(inspect.result.settings).includes('"key":'));
const invalid=await poll(await request('load',{projectId:'../../.env'}));assert.equal(invalid.status,'error');
const source={projectId:'qa-phase2',file:'test.mp4',edit:{start:0,end:2,speed:1,volume:1,fit:'blur'}};
const id=await request('merge',{projectId:'qa-phase2',items:Array(32).fill(source),aspect:'16:9',transition:'dissolve',transDuration:.3});
await sleep(700);
const canceled=await fetch(base+'/api/story/jobs/'+id+'/cancel',{method:'POST'});assert.equal(canceled.status,200);
const result=await poll(id);assert.equal(result.status,'error');assert.match(result.message,/hủy/);
await sleep(1500);
const children=execFileSync('powershell.exe',['-NoProfile','-Command',"Get-CimInstance Win32_Process -Filter \"name='ffmpeg.exe'\" | Select-Object ProcessId,ParentProcessId | ConvertTo-Json -Compress"],{encoding:'utf8'}).trim();
// No other FFmpeg jobs should be active in this QA run (the local-image test uses sd-cli, not FFmpeg yet).
assert.equal(children,'','FFmpeg descendants must stop after cancel');
const stale='qa-stale-story';const state=root+'/.lab-runtime/story-jobs/'+stale;
await writeFile(state+'.json',JSON.stringify({status:'running',message:'old run'}));await writeFile(state+'.owner','-1');
try{const r=await (await fetch(base+'/api/story/jobs/'+stale)).json();assert.equal(r.status,'error');assert.match(r.message,/khởi động lại/);}finally{await unlink(state+'.json');await unlink(state+'.owner');}
await mkdir(root+'/.lab-runtime/story-api',{recursive:true});await writeFile(root+'/.lab-runtime/story-api/verification.json',JSON.stringify({originGuard:true,mediaAllowlist:true,rangePreview:true,maskedSettings:true,pathTraversalRejected:true,cancelTree:true,restartRecovery:true,paidRequests:0},null,2));
console.log('PASS origin/media/path/secret guards, range video preview, owned-worker tree cancellation and stale job recovery.');
