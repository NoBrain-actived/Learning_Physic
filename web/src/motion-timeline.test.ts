import {describe,it,expect} from 'vitest';
import {sampleLayer,sampleCamera,validateTimeline,entrance,type MotionLayer} from './motion-timeline';
const a={x:-.4,y:0,size:.3,rotation:0},b={...a,x:.4};
describe('shot choreography',()=>{
 it('holds a staged reveal, animates it, then holds without cycling',()=>{const l:MotionLayer={asset:'a1',from:a,to:b,easing:'linear',keyframes:[{at:0,pose:a,opacity:0},{at:.25,pose:a,opacity:0},{at:.75,pose:b,opacity:1},{at:1,pose:b,opacity:1}]};validateTimeline(l);expect(sampleLayer(l,.1)).toEqual({...a,opacity:0});expect(sampleLayer(l,.5)).toEqual({x:0,y:0,size:.3,rotation:0,opacity:.5});expect(sampleLayer(l,1)).toEqual({...b,opacity:1});expect(sampleLayer(l,.5)).toEqual(sampleLayer(l,.5));});
 it('rejects unordered keys and out-of-range depth',()=>{expect(()=>validateTimeline({asset:'x',from:a,to:b,easing:'smooth',depth:4})).toThrow();expect(()=>validateTimeline({asset:'x',from:a,to:b,easing:'linear',keyframes:[{at:0,pose:a,opacity:1},{at:0,pose:b,opacity:1}]})).toThrow();});
 it('camera and entrances are direct functions of time',()=>{const c={from:{x:0,y:0,zoom:1},to:{x:.1,y:0,zoom:1.2}};expect(sampleCamera(c,1).zoom).toBe(1.2);expect(sampleCamera(c,0).zoom).toBe(1);expect(entrance('fade',0).opacity).toBe(0);expect(entrance('slide-left',1).offset).toBe(0);expect(sampleCamera(c,.5)).toEqual(sampleCamera(c,.5));});
});
