import {it,expect} from 'vitest';
import {Quaternion,Euler} from 'three';
import {submergedBox} from './buoyancy';
const dimensions={x:.2,y:.2,z:.2},position={x:0,y:0,z:0},rotation={x:0,y:0,z:0,w:1};
const fluid={min:{x:-1,y:-1,z:-1},max:{x:1,y:0,z:1}};
it('clips box volume continuously at the waterline and reports centre of buoyancy',()=>{
 const half=submergedBox(dimensions,position,rotation,fluid);expect(half.volume).toBeCloseTo(.004,10);expect(half.centroid.y).toBeCloseTo(-.05,10);
 expect(submergedBox(dimensions,{x:0,y:.2,z:0},rotation,fluid).volume).toBe(0);
 expect(submergedBox(dimensions,{x:0,y:-.2,z:0},rotation,fluid).volume).toBeCloseTo(.008,10);
 const partial=submergedBox(dimensions,position,rotation,{...fluid,max:{x:0,y:0,z:1}});expect(partial.volume).toBeCloseTo(.002,10);expect(partial.centroid.x).toBeCloseTo(-.05,10);
});
it('rotated boxes preserve total volume and central half immersion',()=>{
 for(const angle of [.1,.5,1.2]){const q=new Quaternion().setFromEuler(new Euler(angle,angle*.7,angle*.3));expect(submergedBox(dimensions,position,q,fluid).volume).toBeCloseTo(.004,10);expect(submergedBox(dimensions,{x:0,y:-.4,z:0},q,fluid).volume).toBeCloseTo(.008,10);}
});
