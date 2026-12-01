/// <reference types="@motion-canvas/core/project" />
import {Logger,PlaybackManager,PlaybackStatus,PlaybackState,SharedWebGLContext,Stage,Vector2,easeInOutCubic} from '@motion-canvas/core';
import {ReadOnlyTimeEvents} from '@motion-canvas/core/lib/scenes/timeEvents';
import {Img,Rect,Scene2D,Txt,makeScene2D} from '@motion-canvas/2d';
import './motion.css';
import {sampleLayer,sampleCamera,entrance,validateTimeline,type MotionLayer,type ShotCamera} from './motion-timeline';
type Transform={x:number;y:number;size:number;rotation:number};
type Layer=MotionLayer;
type Payload={version:number;width:number;height:number;fps:number;duration:number;captionTop?:number;audioTempo?:number;assets:Record<string,{url:string;width:number;height:number;role?:string}>;scene:{id:string;background:string;layers:Layer[];camera?:ShotCamera;transition?:string;presentation?:string};caption:string;audio?:string;notice:string};
declare global{interface Window{__motionReady:boolean;__motionLoad:(p:Payload)=>Promise<void>;__seek:(t:number)=>Promise<void>;__motionState:unknown;}}
const host=document.getElementById('motion-stage')!,note=document.getElementById('motion-note')!,slider=document.getElementById('motion-time') as HTMLInputElement,clock=document.getElementById('motion-clock')!;
class DataScene extends Scene2D{updateNodes<T>(callback:()=>T):T{return this.execute(callback);}}
let data:Payload|null=null,stage:Stage|null=null,scene:DataScene|null=null,manager:PlaybackManager|null=null,gl:SharedWebGLContext|null=null,nodes:{node:Img;layer:Layer;plate?:Rect}[]=[],audio:HTMLAudioElement|null=null,time=0,playing=false,last=0,frame=0,rendering=false;
let background:Img|null=null,loadGeneration=0;
const media=(s:unknown)=>typeof s==='string'&&/^\/story-media\/[A-Za-z0-9_-]+\/[A-Za-z0-9_-]+\.(png|wav|mp3)$/.test(s);
function validate(p:Payload):void{
  if(p.scene.camera)for(const c of [p.scene.camera.from,p.scene.camera.to])if(![c.x,c.y,c.zoom].every(Number.isFinite)||Math.abs(c.x)>.2||Math.abs(c.y)>.2||c.zoom<1||c.zoom>1.3)throw Error('Camera ngoài giới hạn.');
  if(p.scene.transition&&!['cut','fade','slide-left'].includes(p.scene.transition))throw Error('Chuyển cảnh không hỗ trợ.');
  for(const layer of p.scene.layers)validateTimeline(layer);
  if(p.audioTempo!==undefined&&(!Number.isFinite(p.audioTempo)||p.audioTempo<1||p.audioTempo>1.28))throw Error('Tốc độ giọng không hợp lệ.');
  if(p.captionTop!==undefined&&(!Number.isFinite(p.captionTop)||p.captionTop<20||p.captionTop>p.height))throw Error('Vùng phụ đề không hợp lệ.');
  if(p.version!==1||![p.width,p.height,p.duration,p.fps].every(Number.isFinite)||p.width<200||p.width>1920||p.height<200||p.height>1920||p.duration<.2||p.duration>32||p.fps!==30||Object.keys(p.assets).length>6||!media(p.caption)||(p.audio&&!media(p.audio)))throw Error('Cảnh không hợp lệ.');
  for(const asset of Object.values(p.assets))if(!media(asset.url)||!Number.isFinite(asset.width)||!Number.isFinite(asset.height)||asset.width<1||asset.height<1)throw Error('Asset không hợp lệ.');
  if(!p.assets[p.scene.background]||!Array.isArray(p.scene.layers)||p.scene.layers.length>5)throw Error('Thiếu nền/lớp.');
  for(const l of p.scene.layers){if(!p.assets[l.asset]||!['linear','smooth','hold'].includes(l.easing))throw Error('Tham chiếu lớp sai.');for(const t of [l.from,l.to])if(![t.x,t.y,t.size,t.rotation].every(Number.isFinite)||Math.abs(t.x)>.9||t.y<-.85||t.y>.65||t.size<.08||t.size>.95||Math.abs(t.rotation)>45)throw Error('Transform ngoài giới hạn.');}
}
function stop():void{playing=false;cancelAnimationFrame(frame);audio?.pause();document.getElementById('motion-play')!.textContent='▶ Phát';}
async function seek(t:number):Promise<void>{
 if(!data||!scene||!stage||!manager)return;time=Math.max(0,Math.min(data.duration,t));manager.frame=Math.round(time*30);
 const snapshots:unknown[]=[];
 const camera=sampleCamera(data.scene.camera,time/data.duration),entry=entrance(data.scene.transition,time);
 scene.updateNodes(()=>{if(background){const bg=data!.assets[data!.scene.background],factor=Math.max(data!.width/bg.width,data!.height/bg.height)*camera.zoom;const bw=bg.width*factor,bh=bg.height*factor;const bound=(v:number,m:number)=>Math.max(-m,Math.min(m,v));background.size([bw,bh]);background.position([bound(-camera.x*data!.width*.18,(bw-data!.width)/2),bound(-camera.y*data!.height*.18,(bh-data!.height)/2)]);background.opacity(entry.opacity);}
 for(const {node,layer,plate} of nodes){const pose=sampleLayer(layer,time/data!.duration),depth=.4+.6*(layer.depth??1),zoom=1+(camera.zoom-1)*depth;const at=(k:keyof Transform)=>pose[k];const h=data!.height*at('size')*zoom,asset=data!.assets[layer.asset],w=h*asset.width/asset.height,angle=at('rotation')*Math.PI/180;
   const ex=(Math.abs(w*Math.cos(angle))+Math.abs(h*Math.sin(angle)))/2,ey=(Math.abs(w*Math.sin(angle))+Math.abs(h*Math.cos(angle)))/2;
   const bottom=Math.min(data!.height*.75,data!.captionTop??data!.height*.75);
   const scale=Math.min(1,(data!.width-24)/Math.max(1,ex*2),(bottom-24)/Math.max(1,ey*2));const hh=h*scale,ww=w*scale;
   const xx=Math.max(-data!.width/2+ex*scale+12,Math.min(data!.width/2-ex*scale-12,(at('x')*zoom-camera.x*depth+entry.offset)*data!.width/2));
   const yy=Math.max(-data!.height/2+ey*scale+12,Math.min(-data!.height/2+bottom-ey*scale-12,(at('y')*zoom-camera.y*depth)*data!.height/2));
   const opacity=pose.opacity*entry.opacity;node.size([ww,hh]);node.position([xx,yy]);node.rotation(at('rotation'));node.opacity(opacity);plate?.size([ex*scale*2+16,ey*scale*2+16]);plate?.position([xx,yy]);plate?.opacity(opacity);snapshots.push({asset:layer.asset,x:xx,y:yy,width:ww,height:hh,rotation:at('rotation'),opacity});
 }});
 await stage.render(scene,null);slider.value=String(Math.round(time/data.duration*1000));clock.textContent=time.toFixed(2)+'s';window.__motionState={sceneId:data.scene.id,time,camera,layers:snapshots};
}
async function load(p:Payload):Promise<void>{
 validate(p);const generation=++loadGeneration;stop();window.__motionReady=false;audio?.remove();scene?.getView().dispose();gl?.dispose();host.replaceChildren();data=null;nodes=[];background=null;
 await document.fonts.ready;
 await Promise.all([...Object.values(p.assets).map(a=>a.url),p.caption].map(url=>new Promise<void>((resolve,reject)=>{const img=new Image();img.onload=()=>resolve();img.onerror=()=>reject(Error('Không tải được asset'));img.src=url;})));
 if(generation!==loadGeneration)return;data=p;
 manager=new PlaybackManager();manager.fps=30;manager.state=PlaybackState.Paused;const logger=new Logger();gl=new SharedWebGLContext(logger);
 const description={...makeScene2D(function*(){}),name:'validated-motion',size:new Vector2(p.width,p.height),resolutionScale:1,playback:new PlaybackStatus(manager),logger,timeEventsClass:ReadOnlyTimeEvents,sharedWebGLContext:gl};
 // The pinned constructor initializes Variables internally; its description.variables field is unused.
 scene=new DataScene(description as unknown as ConstructorParameters<typeof Scene2D>[0]);stage=new Stage();stage.configure({size:new Vector2(p.width,p.height),resolutionScale:1,background:'#e9dfcd'});stage.finalBuffer.id='motion-canvas';host.append(stage.finalBuffer);
 scene.updateNodes(()=>{const view=scene!.getView(),bg=p.assets[p.scene.background],factor=Math.max(p.width/bg.width,p.height/bg.height);background=new Img({src:bg.url,size:[bg.width*factor,bg.height*factor]});view.add(background);
  for(const layer of p.scene.layers){let plate:Rect|undefined;if(p.assets[layer.asset].role==='character'&&p.scene.presentation!=='scene'){plate=new Rect({fill:'#fff5dc',stroke:'#26211b',lineWidth:Math.max(2,p.width/400),radius:18,shadowColor:'#0004',shadowBlur:10,shadowOffset:[3,5]});view.add(plate);}const node=new Img({src:p.assets[layer.asset].url});view.add(node);nodes.push({node,layer,plate});}
  view.add(new Img({src:p.caption,size:[p.width,p.height]}));view.add(new Txt({text:'HOẠT HÌNH MINH HỌA',fontFamily:'Segoe UI',fontSize:Math.max(10,p.width/95),fill:'#fff6df',shadowColor:'#000',shadowBlur:4,position:[p.width*.32,-p.height*.46]}));
 });
 if(p.audio){audio=document.createElement('audio');audio.hidden=true;audio.src=p.audio;audio.preload='auto';audio.playbackRate=p.audioTempo||1;document.body.append(audio);}
 note.textContent=p.notice;await seek(0);if(generation===loadGeneration)window.__motionReady=true;
}
async function tick(now:number):Promise<void>{if(!playing||!data)return;const dt=Math.min(.15,(now-last)/1000);last=now;if(!rendering){rendering=true;try{await seek(Math.min(data.duration,time+dt));}finally{rendering=false;}}if(time>=data.duration){stop();return;}frame=requestAnimationFrame(tick);}
document.getElementById('motion-play')!.onclick=()=>{if(!data)return;if(playing){stop();return;}if(time>=data.duration)time=0;playing=true;last=performance.now();if(audio){audio.currentTime=time*(data.audioTempo||1);void audio.play().catch(()=>{});}document.getElementById('motion-play')!.textContent='Ⅱ Dừng';frame=requestAnimationFrame(tick);};
document.getElementById('motion-reset')!.onclick=()=>{stop();if(audio)audio.currentTime=0;void seek(0);};slider.oninput=()=>{stop();void seek(Number(slider.value)/1000*(data?.duration||0));};
window.__motionReady=false;window.__motionLoad=load;window.__seek=seek;
window.addEventListener('message',e=>{if(e.origin!==location.origin||e.source!==parent||e.data?.type!=='motion-load')return;void load(e.data.payload).catch(err=>{note.textContent=err.message;});});
window.addEventListener('pagehide',()=>{stop();scene?.getView().dispose();gl?.dispose();});
if(new URLSearchParams(location.search).has('render'))document.body.classList.add('rendering');
parent.postMessage({type:'motion-ready'},location.origin);
