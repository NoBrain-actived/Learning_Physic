export type Pose={x:number;y:number;size:number;rotation:number};
export type Keyframe={at:number;pose:Pose;opacity:number};
export type MotionLayer={asset:string;from:Pose;to:Pose;easing:'linear'|'smooth'|'hold';keyframes?:Keyframe[]|null;depth?:number};
export type CameraPose={x:number;y:number;zoom:number};
export type ShotCamera={from:CameraPose;to:CameraPose};
const clamp=(v:number)=>Math.max(0,Math.min(1,v));
const smooth=(v:number)=>v<.5?4*v*v*v:1-Math.pow(-2*v+2,3)/2;
export function validateTimeline(l:MotionLayer):void{
 const pose=(p:Pose)=>{if(!p||![p.x,p.y,p.size,p.rotation].every(Number.isFinite)||Math.abs(p.x)>.9||p.y<-.85||p.y>.65||p.size<.08||p.size>.95||Math.abs(p.rotation)>45)throw Error('Pose ngoài giới hạn.');};pose(l.from);pose(l.to);
 if(l.depth!==undefined&&(!Number.isFinite(l.depth)||l.depth<0||l.depth>1))throw Error('Depth ngoài giới hạn.');
 if(l.keyframes!=null){const k=l.keyframes;if(!Array.isArray(k)||k.length<2||k.length>4||k[0].at!==0||k.at(-1)!.at!==1)throw Error('Keyframe phải bắt đầu0 và kết thúc1.');
 let last=-1;for(const f of k){pose(f.pose);if(!Number.isFinite(f.at)||f.at<=last||f.at<0||f.at>1||!Number.isFinite(f.opacity)||f.opacity<0||f.opacity>1)throw Error('Keyframe sai thời gian/opacity.');last=f.at;}
 }
}
export function sampleLayer(l:MotionLayer,t:number):Pose&{opacity:number}{
 let a=l.from,b=l.to,f=clamp(t),oa=1,ob=1;
 if(l.keyframes?.length){const keys=l.keyframes;if(f===1)return {...keys.at(-1)!.pose,opacity:keys.at(-1)!.opacity};let i=0;while(i<keys.length-2&&f>=keys[i+1].at)i++;const start=keys[i],end=keys[i+1];a=start.pose;b=end.pose;oa=start.opacity;ob=end.opacity;f=clamp((f-start.at)/(end.at-start.at));}
 if(l.easing==='hold')f=0;else if(l.easing==='smooth')f=smooth(f);
 return {x:a.x+(b.x-a.x)*f,y:a.y+(b.y-a.y)*f,size:a.size+(b.size-a.size)*f,rotation:a.rotation+(b.rotation-a.rotation)*f,opacity:oa+(ob-oa)*f};
}
export function sampleCamera(camera:ShotCamera|undefined,t:number):CameraPose{
 if(!camera)return {x:0,y:0,zoom:1};const f=smooth(clamp(t));
 return {x:camera.from.x+(camera.to.x-camera.from.x)*f,y:camera.from.y+(camera.to.y-camera.from.y)*f,zoom:camera.from.zoom+(camera.to.zoom-camera.from.zoom)*f};
}
export function entrance(kind:string|undefined,seconds:number):{opacity:number;offset:number}{
 const f=smooth(clamp(seconds/.45));return {opacity:kind==='fade'?f:1,offset:kind==='slide-left'?(1-f)*.2:0};
}
