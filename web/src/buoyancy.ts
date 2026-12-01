import {Vector3,Quaternion} from 'three';
import type {XYZ} from './simulation-types';
type Bounds={min:XYZ;max:XYZ};
// Convex polyhedron clipping, then signed tetrahedra. No voxel sampling or fixed force.
export function submergedBox(dimensions:XYZ,position:XYZ,rotation:{x:number;y:number;z:number;w:number},fluid:Bounds):{volume:number;centroid:XYZ}{
 const q=new Quaternion(rotation.x,rotation.y,rotation.z,rotation.w),p=new Vector3(position.x,position.y,position.z);
 const vertices=[[-1,-1,-1],[1,-1,-1],[1,1,-1],[-1,1,-1],[-1,-1,1],[1,-1,1],[1,1,1],[-1,1,1]].map(([x,y,z])=>new Vector3(x*dimensions.x/2,y*dimensions.y/2,z*dimensions.z/2).applyQuaternion(q).add(p));
 let faces=[[0,3,2,1],[4,5,6,7],[0,1,5,4],[3,7,6,2],[0,4,7,3],[1,2,6,5]].map(ids=>ids.map(i=>vertices[i]));
 const planes:Array<[Vector3,number]>=[[new Vector3(1,0,0),fluid.max.x],[new Vector3(-1,0,0),-fluid.min.x],[new Vector3(0,1,0),fluid.max.y],[new Vector3(0,-1,0),-fluid.min.y],[new Vector3(0,0,1),fluid.max.z],[new Vector3(0,0,-1),-fluid.min.z]];
 const eps=1e-10;
 for(const [normal,offset] of planes){
  const next:Vector3[][]=[],cuts:Vector3[]=[];
  for(const face of faces){const clipped:Vector3[]=[];for(let i=0;i<face.length;i++){const a=face[i],b=face[(i+1)%face.length],da=normal.dot(a)-offset,db=normal.dot(b)-offset,insideA=da<=eps,insideB=db<=eps;if(insideA)clipped.push(a);if(insideA!==insideB){const v=a.clone().lerp(b,da/(da-db));clipped.push(v);if(!cuts.some(c=>c.distanceToSquared(v)<eps*eps))cuts.push(v);}}if(clipped.length>=3)next.push(clipped);}
  if(cuts.length>=3){const center=cuts.reduce((s,v)=>s.add(v),new Vector3()).multiplyScalar(1/cuts.length),u=new Vector3(Math.abs(normal.x)<.9?1:0,Math.abs(normal.x)<.9?0:1,0).cross(normal).normalize(),v=normal.clone().cross(u);cuts.sort((a,b)=>Math.atan2(v.dot(a.clone().sub(center)),u.dot(a.clone().sub(center)))-Math.atan2(v.dot(b.clone().sub(center)),u.dot(b.clone().sub(center))));next.push(cuts);}
  faces=next;if(!faces.length)return {volume:0,centroid:{...position}};
 }
 const origin=faces.flat().reduce((s,v)=>s.add(v),new Vector3()).multiplyScalar(1/faces.flat().length);let volume=0;const centroid=new Vector3();
 for(const face of faces)for(let i=1;i<face.length-1;i++){const a=face[0],b=face[i],c=face[i+1],v=a.clone().sub(origin).dot(b.clone().sub(origin).cross(c.clone().sub(origin)))/6;volume+=v;centroid.add(a.clone().add(b).add(c).add(origin).multiplyScalar(v/4));}
 if(volume<=1e-14)return {volume:0,centroid:{...position}};
 centroid.multiplyScalar(1/volume);return {volume:Math.min(volume,dimensions.x*dimensions.y*dimensions.z),centroid:{x:centroid.x,y:centroid.y,z:centroid.z}};
}
