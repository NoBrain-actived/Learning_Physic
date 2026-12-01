// Exact-frame Motion Canvas export. No model calls, generated code, remote assets or wall-clock capture.
import {createServer} from 'node:http';
import {readFile,stat,writeFile} from 'node:fs/promises';
import {createReadStream,createWriteStream} from 'node:fs';
import {resolve,dirname,extname,sep} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {createHash} from 'node:crypto';
import puppeteer from './node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..'),input=resolve(process.argv[2]||''),output=resolve(process.argv[3]||'');
if(!input.startsWith(root+sep)||!output.startsWith(root+sep)||extname(output)!=='.mp4')throw Error('Paths must remain inside Physics Studio');
const source=await readFile(input,'utf8');if(source.length>200000)throw Error('Payload too large');const p=JSON.parse(source);
if(p.fps!==30||!Number.isFinite(p.duration)||p.duration<.2||p.duration>32)throw Error('Invalid frame budget');
const server=createServer(async(req,res)=>{try{
 const path=new URL(req.url,'http://localhost').pathname;let file;
 if(path==='/motion-preview')file=resolve(root,'web/dist/motion.html');
 else if(/^\/assets\/[A-Za-z0-9_.\/-]+$/.test(path)){file=resolve(root,'web/dist','.'+path);if(!file.startsWith(resolve(root,'web/dist/assets')+sep))throw Error();}
 else if(/^\/story-media\/[A-Za-z0-9_-]+\/[A-Za-z0-9_-]+\.(png|wav|mp3)$/.test(path))file=resolve(root,'story-projects',path.slice('/story-media/'.length));
 else throw Error();
 const size=(await stat(file)).size;res.setHeader('Content-Type',({'.html':'text/html','.js':'application/javascript','.css':'text/css','.png':'image/png','.wav':'audio/wav','.woff2':'font/woff2'})[extname(file)]||'application/octet-stream');res.setHeader('Content-Length',size);createReadStream(file).pipe(res);
 }catch{res.writeHead(404);res.end();}});
await new Promise(r=>server.listen(0,'127.0.0.1',r));const origin='http://127.0.0.1:'+server.address().port;
let browser,ffmpeg;const temp=output.replace(/\.mp4$/,'-part.mp4');const errors=[];
try{
 browser=await puppeteer.launch({executablePath:process.env.PHYSICS_CHROME||'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true,args:['--disable-gpu','--hide-scrollbars'],timeout:60000});
 const page=await browser.newPage();await page.setViewport({width:p.width,height:p.height,deviceScaleFactor:1});await page.setRequestInterception(true);
 page.on('request',r=>r.url().startsWith(origin+'/')||r.url().startsWith('data:')?r.continue():r.abort());page.on('pageerror',e=>errors.push(e.message));
 await page.goto(origin+'/motion-preview?render=1');await page.waitForFunction(()=>typeof window.__motionLoad==='function',{timeout:45000});await page.evaluate(p=>window.__motionLoad(p),p);
 const hash=async(t)=>{await page.evaluate(t=>window.__seek(t),t);return createHash('sha256').update(await page.$eval('#motion-canvas',n=>n.toDataURL())).digest('hex');};
 const times=[0,p.duration*.25,p.duration*.75];const expected=[];for(const t of times)expected.push(await hash(t));
 for(const i of [2,0,1,1])if(await hash(times[i])!==expected[i])throw Error('Motion preview is not seek deterministic');
 const second=await browser.newPage();await second.setViewport({width:p.width,height:p.height,deviceScaleFactor:1});await second.goto(origin+'/motion-preview?render=1');await second.waitForFunction(()=>typeof window.__motionLoad==='function');await second.evaluate(p=>window.__motionLoad(p),p);await second.evaluate(t=>window.__seek(t),times[2]);
 if(createHash('sha256').update(await second.$eval('#motion-canvas',n=>n.toDataURL())).digest('hex')!==expected[2])throw Error('Cold/warm seek mismatch');await second.close();
 const log=createWriteStream(output+'.render.log');ffmpeg=spawn('ffmpeg',['-y','-v','error','-f','image2pipe','-framerate','30','-i','pipe:0','-an','-c:v','libx264','-preset','veryfast','-crf','21','-pix_fmt','yuv420p','-movflags','+faststart',temp],{windowsHide:true,stdio:['pipe','ignore','pipe']});ffmpeg.stderr.pipe(log);ffmpeg.stdin.on('error',()=>{});
 let failure=null;ffmpeg.on('error',e=>failure=e);const exited=once(ffmpeg,'exit');const frames=Math.round(p.duration*30);
 for(let frame=0;frame<frames;frame++){
  await page.evaluate(t=>window.__seek(t),frame/30);const raw=await page.$eval('#motion-canvas',n=>n.toDataURL('image/png').split(',')[1]);
  if(failure||ffmpeg.exitCode!==null)throw failure||Error('FFmpeg stopped');
  if(!ffmpeg.stdin.write(Buffer.from(raw,'base64')))await once(ffmpeg.stdin,'drain');
 }
 ffmpeg.stdin.end();const [code]=await exited;log.end();if(code!==0||errors.length)throw Error('Motion rendering failed: '+errors.join(';'));
 const {rename}=await import('node:fs/promises');await rename(temp,output);await writeFile(output+'.seek.json',JSON.stringify({engine:'@motion-canvas/2d',version:'3.17.2',frames,fps:30,duration:frames/30,sameTwice:true,orderIndependent:true,coldEqualsWarm:true,hashes:expected,errors},null,2));
 console.log(JSON.stringify({engine:'Motion Canvas',frames,output}));
}finally{ffmpeg?.kill();await browser?.close();await new Promise(r=>server.close(r));}
