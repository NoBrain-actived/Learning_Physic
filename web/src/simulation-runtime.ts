import {submergedBox} from './buoyancy';
import {Quaternion,Euler,Vector3} from 'three';
import type * as RAPIER from '@dimforge/rapier3d-compat';
import type { Entity, SceneData } from './types';
import type { SimulationSpec, SimulationJoint, XYZ } from './simulation-types';
export type { SimulationSpec, SimulationQuantity, XYZ } from './simulation-types';
const DT=1/120, MAX_TIME=600, MAX_EVENTS=20000, LIMIT=1e6;
const zero=():XYZ=>({x:0,y:0,z:0});
function finite(n:number, max=LIMIT):number { if(!Number.isFinite(n)||Math.abs(n)>max)throw Error('Unsafe simulation number');return n; }
function vector(v:XYZ):XYZ {finite(v.x);finite(v.y);finite(v.z);return v;}
function norm(v:XYZ):XYZ {vector(v);const l=Math.hypot(v.x,v.y,v.z);if(l<1e-9)throw Error('Zero direction');return {x:v.x/l,y:v.y/l,z:v.z/l};}
function rotate(v:XYZ,q:{x:number;y:number;z:number;w:number}):XYZ {const tx=2*(q.y*v.z-q.z*v.y),ty=2*(q.z*v.x-q.x*v.z),tz=2*(q.x*v.y-q.y*v.x);return {x:v.x+q.w*tx+q.y*tz-q.z*ty,y:v.y+q.w*ty+q.z*tx-q.x*tz,z:v.z+q.w*tz+q.x*ty-q.y*tx};}
type Pose={position:XYZ;rotation:XYZ};
type Event={tick:number;kind:'pose';id:string;pose:Pose}|{tick:number;kind:'quantity';id:string;value:number}|{tick:number;kind:'gravity';enabled:boolean}|{tick:number;kind:'hold';id:string;target:XYZ}|{tick:number;kind:'move';target:XYZ}|{tick:number;kind:'release'};
let engine:Promise<typeof RAPIER>|undefined;
/** Fixed-step, local-only mechanical component graph. All public times are seconds. */
export class SimulationRuntime {
  private world!:RAPIER.World;
  private bodies=new Map<string,RAPIER.RigidBody>();
  private colliders=new Map<string,RAPIER.Collider>();
  private joints:RAPIER.ImpulseJoint[]=[];
  private values=new Map<string,number>();
  private events:Event[]=[];
  private cursor=0;
  private tick=0;
  private dead=false;
  private gravityOn=true;
  private held:string|null=null;
  private heldTarget:XYZ|null=null;
  private controlled=new Map<string,Pose>();
  private constructor(private rapier:typeof RAPIER,private spec:SimulationSpec,private scene:SceneData){this.validate();try{this.build();}catch(e){this.world?.free();throw e;}}
  static async create(spec:SimulationSpec,scene:SceneData):Promise<SimulationRuntime>{engine??=import('@dimforge/rapier3d-compat').then(async r=>{await r.init();return r;});return new SimulationRuntime(await engine,structuredClone(spec),structuredClone(scene));}
  get time(){return this.tick*DT;}
  get gravityEnabled(){return this.gravityOn;}
  get heldId(){return this.held;}
  get controllableIds(){if(this.spec.fluids?.length)return [];return this.spec.bodies.filter(b=>b.type==='fixed'&&b.collider!=='none').map(b=>b.entityId);}
  get interactiveIds(){return [...this.spec.bodies.filter(b=>b.type==='dynamic'&&b.interactive).map(b=>b.entityId),...this.controllableIds];}
  controlTarget(id:string):Pose{this.alive();if(!this.controllableIds.includes(id))throw Error('Body is not a controllable support');const target=this.controlled.get(id),e=this.scene.entities.find(e=>e.id===id)!;return structuredClone(target??{position:{x:e.position.x,y:e.position.y,z:e.position.z??0},rotation:{x:e.rotation?.x??0,y:e.rotation?.y??0,z:e.rotation?.z??0}});}
  setControlledPose(id:string,pose:Pose){this.alive();this.controlTarget(id);vector(pose.position);vector(pose.rotation);if(this.scene.dimension!=='3d'&&(pose.position.z!==0||pose.rotation.x!==0||pose.rotation.y!==0))throw Error('2D support must stay in XY');if([pose.rotation.x,pose.rotation.y,pose.rotation.z].some(v=>Math.abs(v)>Math.PI))throw Error('Rotation must be within +/-180 degrees');this.record({tick:this.tick,kind:'pose',id,pose:{position:this.clamp(pose.position,id,new Quaternion().setFromEuler(new Euler(pose.rotation.x,pose.rotation.y,pose.rotation.z,'XYZ'))),rotation:{...pose.rotation}}});}
  private moveSupports(){for(const [id,target] of this.controlled){const b=this.bodies.get(id)!,p=b.translation(),d={x:target.position.x-p.x,y:target.position.y-p.y,z:target.position.z-p.z},length=Math.hypot(d.x,d.y,d.z),factor=length>0?Math.min(1,2*DT/length):0;const next={x:p.x+d.x*factor,y:p.y+d.y*factor,z:p.z+d.z*factor};const q=b.rotation(),from=new Quaternion(q.x,q.y,q.z,q.w),to=new Quaternion().setFromEuler(new Euler(target.rotation.x,target.rotation.y,target.rotation.z,'XYZ')),angle=from.angleTo(to);from.slerp(to,angle>0?Math.min(1,(Math.PI/3)*DT/angle):1);b.setNextKinematicTranslation(this.clamp(next,id,from));b.setNextKinematicRotation(from);}}
  private alive(){if(this.dead)throw Error('Simulation disposed');}
  quantityValue(id:string):number {this.alive();const v=this.values.get(id);if(v===undefined)throw Error('Unknown quantity');return v;}
  private q(id:string|undefined,fallback=0){return id===undefined?fallback:this.quantityValue(id);}
  private validate(){
    if(this.spec.version!==1||this.spec.engine!=='rapier3d'||this.spec.bodies.length<1||this.spec.bodies.length>128||this.spec.quantities.length>256||(this.spec.joints?.length??0)>128||(this.spec.forces?.length??0)>128)throw Error('Unsupported simulation graph');
    for(const q of this.spec.quantities){if(!q.id||this.values.has(q.id)||!q.label||!['kg','m','s','m/s','m/s2','N','N/m','kg/s','1','rad','1/s','kg/m3'].includes(q.unit)||!q.source||!(q.source.kind==='given'?q.source.quote:q.source.kind==='assumption'?q.source.reason:false))throw Error('Invalid quantity');finite(q.value);this.values.set(q.id,q.value);}
    const ref=(id:string|undefined,unit:string,required=false)=>{if(id===undefined){if(required)throw Error('Missing quantity');return;}const q=this.spec.quantities.find(q=>q.id===id);if(!q||q.unit!==unit)throw Error('Invalid quantity unit/reference');};
    ref(this.spec.gravity?.magnitude,'m/s2');
    const ids=new Set<string>();
    for(const b of this.spec.bodies){if(ids.has(b.entityId)||!['dynamic','fixed'].includes(b.type))throw Error('Invalid body');ids.add(b.entityId);const e=this.scene.entities.find(e=>e.id===b.entityId);if(!e)throw Error('Unknown entity');vector({x:e.position.x,y:e.position.y,z:e.position.z??0});if(e.rotation)vector({x:e.rotation.x,y:e.rotation.y,z:e.rotation.z??0});if(b.type==='dynamic'&&Boolean(b.mass)===Boolean(b.density))throw Error('Dynamic body needs exactly one mass or density');ref(b.mass,'kg');ref(b.density,'kg/m3');ref(b.depth,'m');if(b.density&&e.shape!=='box')throw Error('Density body must be a box');if(this.scene.dimension!=='3d'&&(b.density||this.spec.fluids?.some(f=>f.bodies.includes(b.entityId)))&&!b.depth)throw Error('2D buoyancy requires physical depth');ref(b.friction,'1');ref(b.restitution,'1');ref(b.damping,'1/s');for(const a of ['x','y','z'] as const)ref(b.initialVelocity?.[a],'m/s');this.colliderDesc(e,b.collider??'auto',b.depth?this.q(b.depth):undefined);}
    const joints=new Set<string>();for(const j of this.spec.joints??[]){if(joints.has(j.id)||!ids.has(j.a)||!ids.has(j.b)||j.a===j.b||!['rope','spring','spherical','revolute'].includes(j.kind))throw Error('Invalid joint');joints.add(j.id);vector(j.anchorA);vector(j.anchorB);ref(j.length,'m',j.kind==='rope'||j.kind==='spring');ref(j.stiffness,'N/m',j.kind==='spring');ref(j.damping,'kg/s',j.kind==='spring');if(j.kind==='revolute')norm(j.axis!);}
    for(const f of this.spec.forces??[]){if(!ids.has(f.body))throw Error('Invalid force body');norm(f.direction);ref(f.magnitude,'N',true);}
    const fluidBodies=new Set<string>();for(const f of this.spec.fluids??[]){ref(f.density,'kg/m3',true);ref(f.linearDrag,'kg/s');ref(f.angularDamping,'1/s');const water=this.scene.entities.find(e=>e.id===f.entityId);if(!this.spec.gravity||!water||water.shape!=='box'||water.parts?.length||water.motion.kind!=='static'||this.spec.bodies.some(b=>b.entityId===f.entityId)||water.rotation&&(water.rotation.x||water.rotation.y||water.rotation.z))throw Error('Fluid must be a static noncolliding box');for(const id of f.bodies){const body=this.spec.bodies.find(b=>b.entityId===id),e=this.scene.entities.find(e=>e.id===id);if(fluidBodies.has(id)||!body||body.type!=='dynamic'||!e||e.shape!=='box'||e.parts?.length||!['auto','box'].includes(body.collider??'auto'))throw Error('Buoyancy requires a unique dynamic box');fluidBodies.add(id);}}
    const bounds=this.scene.bounds;for(const n of [bounds.xMin,bounds.xMax,bounds.yMin,bounds.yMax,bounds.zMin??-100,bounds.zMax??100])finite(n);if(bounds.xMin>=bounds.xMax||bounds.yMin>=bounds.yMax||(bounds.zMin??-100)>=(bounds.zMax??100))throw Error('Invalid bounds');
    for(const q of this.spec.quantities)this.checkValue(q.id,q.value);
  }
  private checkValue(id:string,value:number){finite(value);if(this.spec.fluids?.some(f=>f.linearDrag===id)&&value>1e5||this.spec.fluids?.some(f=>f.angularDamping===id)&&value>100)throw Error('Fluid coefficient outside supported limits');const q=this.spec.quantities.find(q=>q.id===id);if(!q)throw Error('Unknown quantity');const positive=this.spec.bodies.some(b=>b.mass===id||b.density===id||b.depth===id)||this.spec.fluids?.some(f=>f.density===id)||this.spec.joints?.some(j=>j.length===id||j.stiffness===id);const nonnegative=positive||this.spec.fluids?.some(f=>f.linearDrag===id||f.angularDamping===id)||this.spec.forces?.some(f=>f.magnitude===id)||this.spec.gravity?.magnitude===id||this.spec.bodies.some(b=>b.friction===id||b.restitution===id||b.damping===id)||this.spec.joints?.some(j=>j.damping===id);if(this.spec.gravity?.magnitude===id&&value>1000||this.spec.bodies.some(b=>b.friction===id)&&value>5||this.spec.bodies.some(b=>b.damping===id)&&value>100||q.unit==='m/s'&&Math.abs(value)>10000||this.spec.joints?.some(j=>j.length===id)&&value>10000)throw Error('Quantity outside supported limits');if((positive&&value<=0)||(nonnegative&&value<0)||this.spec.bodies.some(b=>b.restitution===id)&&value>1)throw Error('Quantity outside physical limits');}
  private colliderDesc(e:Entity,kind:string,depth?:number):RAPIER.ColliderDesc|null {
    if(kind==='none')return null;
    if((e.parts?.length||e.shape==='model')&&kind!=='box')throw Error('Composite geometry requires an explicit box approximation');
    const explicit=kind!=='auto';if(!explicit){if(e.parts?.length||!['sphere','box','cylinder'].includes(e.shape))throw Error('Unsupported collider geometry');kind=e.shape;}
    if(!['sphere','box','cylinder'].includes(kind))throw Error('Unsupported collider');
    const d=e.dimensions??(kind==='sphere'?{x:2*e.size,y:2*e.size,z:2*e.size}:kind==='cylinder'?{x:2*e.size,y:e.height??1,z:2*e.size}:{x:e.size,y:e.height??e.size,z:depth??e.size});
    const x=d.x,y=d.y,z=d.z??(this.scene.dimension==='3d'?NaN:kind==='box'?e.size:x);for(const n of [x,y,z])if(finite(n,1e4)<=0)throw Error('Invalid collider dimensions');
    if(kind==='sphere'){if(Math.abs(x-y)>1e-6||Math.abs(x-z)>1e-6)throw Error('Sphere requires uniform dimensions');return this.rapier.ColliderDesc.ball(x/2);}
    if(kind==='cylinder'){if(Math.abs(x-z)>1e-6)throw Error('Cylinder requires circular cross-section');return this.rapier.ColliderDesc.cylinder(y/2,x/2);}
    return this.rapier.ColliderDesc.cuboid(x/2,y/2,z/2);
  }
  private build(){
    this.values=new Map(this.spec.quantities.map(q=>[q.id,q.value]));this.gravityOn=true;this.held=null;this.heldTarget=null;this.tick=0;this.cursor=0;this.controlled.clear();this.bodies.clear();this.colliders.clear();this.joints=[];
    this.world=new this.rapier.World({x:0,y:-this.q(this.spec.gravity?.magnitude),z:0});this.world.timestep=DT;
    for(const b of this.spec.bodies){const e=this.scene.entities.find(e=>e.id===b.entityId)!;const desc=b.type==='fixed'?this.rapier.RigidBodyDesc.fixed():this.rapier.RigidBodyDesc.dynamic();desc.setTranslation(e.position.x,e.position.y,this.scene.dimension==='3d'?e.position.z??0:0).setLinvel(this.q(b.initialVelocity?.x),this.q(b.initialVelocity?.y),this.scene.dimension==='3d'?this.q(b.initialVelocity?.z):0).setCcdEnabled(true).setCanSleep(false);
      if(this.scene.dimension!=='3d')desc.enabledTranslations(true,true,false).enabledRotations(false,false,true);
      const r=e.rotation;if(r){const x=r.x/2,y=r.y/2,z=(r.z??0)/2;desc.setRotation({x:Math.sin(x)*Math.cos(y)*Math.cos(z)+Math.cos(x)*Math.sin(y)*Math.sin(z),y:Math.cos(x)*Math.sin(y)*Math.cos(z)-Math.sin(x)*Math.cos(y)*Math.sin(z),z:Math.cos(x)*Math.cos(y)*Math.sin(z)+Math.sin(x)*Math.sin(y)*Math.cos(z),w:Math.cos(x)*Math.cos(y)*Math.cos(z)-Math.sin(x)*Math.sin(y)*Math.sin(z)});}
      const body=this.world.createRigidBody(desc);this.bodies.set(b.entityId,body);const cd=this.colliderDesc(e,b.collider??'auto',b.depth?this.q(b.depth):undefined);if(cd)this.colliders.set(b.entityId,this.world.createCollider(cd.setDensity(0),body));this.updateBody(b.entityId);
    }this.rebuildJoints();
  }
  private updateBody(id:string){const b=this.spec.bodies.find(b=>b.entityId===id)!,body=this.bodies.get(id)!,c=this.colliders.get(id),mass=b.type==='fixed'?0:this.bodyMass(id);if(c){body.setAdditionalMass(0,true);c.setMass(mass);}else body.setAdditionalMass(mass,true);body.recomputeMassPropertiesFromColliders();body.setLinearDamping(this.q(b.damping));c?.setFriction(this.q(b.friction));c?.setRestitution(this.q(b.restitution));}
  private rebuildJoints(){for(const j of this.joints)this.world.removeImpulseJoint(j,true);this.joints=[];for(const j of this.spec.joints??[]){const J=this.rapier.JointData;const d=j.kind==='rope'?J.rope(this.q(j.length),j.anchorA,j.anchorB):j.kind==='spring'?J.spring(this.q(j.length),this.q(j.stiffness),this.q(j.damping),j.anchorA,j.anchorB):j.kind==='spherical'?J.spherical(j.anchorA,j.anchorB):J.revolute(j.anchorA,j.anchorB,norm(j.axis!));this.joints.push(this.world.createImpulseJoint(d,this.bodies.get(j.a)!,this.bodies.get(j.b)!,true));}}
  private boxDimensions(id:string):XYZ{const e=this.scene.entities.find(e=>e.id===id)!,b=this.spec.bodies.find(b=>b.entityId===id)!;return e.dimensions?{x:e.dimensions.x,y:e.dimensions.y,z:e.dimensions.z??0}:{x:e.size,y:e.height??e.size,z:this.q(b.depth,e.size)};}
  bodyMass(id:string):number{const b=this.spec.bodies.find(b=>b.entityId===id);if(!b)throw Error('Unknown body');if(b.type==='fixed')return 0;if(b.density){const d=this.boxDimensions(id);return finite(this.q(b.density)*d.x*d.y*d.z);}return this.q(b.mass);}
  fluidState(id:string){const f=this.spec.fluids?.find(f=>f.bodies.includes(id));if(!f)return null;const water=this.scene.entities.find(e=>e.id===f.entityId)!,d=water.dimensions??{x:water.size,y:water.height??water.size,z:20000},p=water.position,b=this.bodies.get(id)!,dimensions=this.boxDimensions(id),volume=dimensions.x*dimensions.y*dimensions.z;const wet=submergedBox(dimensions,b.translation(),b.rotation(),{min:{x:p.x-d.x/2,y:p.y-d.y/2,z:this.scene.dimension==='3d'?(p.z??0)-(d.z??0)/2:-10000},max:{x:p.x+d.x/2,y:p.y+d.y/2,z:this.scene.dimension==='3d'?(p.z??0)+(d.z??0)/2:10000}});return {volume:wet.volume,totalVolume:volume,fraction:wet.volume/volume,centroid:wet.centroid,buoyancy:this.q(f.density)*(this.gravityOn?this.q(this.spec.gravity?.magnitude):0)*wet.volume,mass:this.bodyMass(id)};}
  private applyBuoyancy(){for(const fluid of this.spec.fluids??[])for(const id of fluid.bodies){if(id===this.held)continue;const b=this.bodies.get(id)!,state=this.fluidState(id)!;b.setAngularDamping(this.q(fluid.angularDamping)*state.fraction);if(state.volume<=0)continue;b.addForceAtPoint({x:0,y:state.buoyancy,z:0},state.centroid,true);const velocity=b.linvel(),coefficient=state.mass/DT*(1-Math.exp(-this.q(fluid.linearDrag)*state.fraction*DT/state.mass));b.addForce({x:-coefficient*velocity.x,y:-coefficient*velocity.y,z:-coefficient*velocity.z},true);}}
  state(id:string){this.alive();const b=this.bodies.get(id);if(!b)return null;const p=b.translation(),r=b.rotation(),v=b.linvel();vector(p);vector(v);return {position:{...p},rotation:{...r},velocity:{...v}};}
  private anchor(id:string,a:XYZ):XYZ {const b=this.bodies.get(id)!,p=b.translation(),r=rotate(a,b.rotation());return {x:p.x+r.x,y:p.y+r.y,z:p.z+r.z};}
  jointSegments(){this.alive();return (this.spec.joints??[]).map(j=>({id:j.id,a:this.anchor(j.a,j.anchorA),b:this.anchor(j.b,j.anchorB)}));}
  private record(e:Event){this.alive();if(e.kind!=='release'&&this.events.filter(e=>e.tick<=this.tick).length>=MAX_EVENTS)throw Error('Simulation input history limit');this.events=this.events.filter(e=>e.tick<=this.tick);this.events.push(e);this.cursor=this.events.length;this.apply(e);}
  setQuantity(id:string,value:number){this.alive();if(this.spec.bodies.some(b=>b.depth===id))throw Error('Độ sâu là hình học cố định; sửa project và dựng lại để thay kích thước.');this.checkValue(id,value);for(const body of this.spec.bodies)if(body.density===id){const d=this.boxDimensions(body.entityId);finite(value*d.x*d.y*d.z);}this.record({tick:this.tick,kind:'quantity',id,value});}
  setGravityEnabled(enabled:boolean){this.record({tick:this.tick,kind:'gravity',enabled:!!enabled});}
  hold(id:string,target?:XYZ){this.alive();if(!this.interactiveIds.includes(id))throw Error('Body is not interactive');this.record({tick:this.tick,kind:'hold',id,target:this.clamp(target??this.bodies.get(id)!.translation(),id)});}
  moveHeld(target:XYZ){this.alive();if(!this.held)throw Error('No held body');this.record({tick:this.tick,kind:'move',target:this.clamp(target,this.held)});}
  release(){this.record({tick:this.tick,kind:'release'});}
  private extents(id:string,rotation?:{x:number;y:number;z:number;w:number}):XYZ{
    const e=this.scene.entities.find(e=>e.id===id)!;
    if(e.shape==='sphere'&&!e.parts?.length){const radius=e.dimensions?Math.max(e.dimensions.x,e.dimensions.y,e.dimensions.z??0)/2:e.size;return {x:radius,y:radius,z:this.scene.dimension==='3d'?radius:0};}
    const d=e.dimensions??{x:e.shape==='cylinder'?e.size*2:e.size,y:e.height??e.size,z:e.shape==='cylinder'?e.size*2:e.size};const h={x:d.x/2,y:d.y/2,z:this.scene.dimension==='3d'?(d.z??e.size)/2:0};
    for(const p of e.parts??[]){const radius=Math.hypot(p.dimensions.x,p.dimensions.y,p.dimensions.z??0)/2;for(const a of ['x','y','z'] as const)h[a]=Math.max(h[a],Math.abs(p.position[a]??0)+radius);}
    const r=rotation??this.bodies.get(id)!.rotation(),q=new Quaternion(r.x,r.y,r.z,r.w),out=zero();for(const x of [-h.x,h.x])for(const y of [-h.y,h.y])for(const z of [-h.z,h.z]){const v=new Vector3(x,y,z).applyQuaternion(q);for(const a of ['x','y','z'] as const)out[a]=Math.max(out[a],Math.abs(v[a]));}return out;
  }
  private clamp(v:XYZ,id:string,rotation?:{x:number;y:number;z:number;w:number}){vector(v);const b=this.scene.bounds,h=this.extents(id,rotation);const axis=(n:number,min:number,max:number,half:number)=>{if(max-min<2*half-1e-6)throw Error('Vật sau khi xoay không vừa vùng quan sát; hãy mở rộng bounds hoặc giảm góc.');return Math.max(min+half,Math.min(max-half,n));};return {x:axis(v.x,b.xMin,b.xMax,h.x),y:axis(v.y,b.yMin,b.yMax,h.y),z:this.scene.dimension==='3d'?axis(v.z,b.zMin??-100,b.zMax??100,h.z):0};}
  outOfBoundsIds(){this.alive();const b=this.scene.bounds;return this.spec.bodies.filter(spec=>{const body=this.bodies.get(spec.entityId)!,p=body.translation(),h=this.extents(spec.entityId);return p.x-h.x<b.xMin-1e-5||p.x+h.x>b.xMax+1e-5||p.y-h.y<b.yMin-1e-5||p.y+h.y>b.yMax+1e-5||this.scene.dimension==='3d'&&(p.z-h.z<(b.zMin??-100)-1e-5||p.z+h.z>(b.zMax??100)+1e-5);}).map(b=>b.entityId);}
  private placeHeld(){if(!this.held||!this.heldTarget)return;if(this.controllableIds.includes(this.held)){this.controlled.get(this.held)!.position={...this.heldTarget};return;}const b=this.bodies.get(this.held)!,p={...this.heldTarget};
    // Project a dragged body onto each rope connected to a fixed anchor.
    for(let i=0;i<8;i++)for(const j of this.spec.joints??[]){if(j.kind!=='rope'||(j.a!==this.held&&j.b!==this.held))continue;const other=j.a===this.held?j.b:j.a;if(this.spec.bodies.find(b=>b.entityId===other)?.type!=='fixed')continue;const fixed=this.anchor(other,j.a===this.held?j.anchorB:j.anchorA),off=rotate(j.a===this.held?j.anchorA:j.anchorB,b.rotation()),d={x:p.x+off.x-fixed.x,y:p.y+off.y-fixed.y,z:p.z+off.z-fixed.z},l=Math.hypot(d.x,d.y,d.z),max=this.q(j.length);if(l>max){p.x=fixed.x+d.x*max/l-off.x;p.y=fixed.y+d.y*max/l-off.y;p.z=fixed.z+d.z*max/l-off.z;}}
    b.setTranslation(p,true);b.setNextKinematicTranslation(p);b.setLinvel(zero(),true);b.setAngvel(zero(),true);
  }
  private apply(e:Event){if(e.kind==='pose'){this.bodies.get(e.id)!.setBodyType(this.rapier.RigidBodyType.KinematicPositionBased,true);this.controlled.set(e.id,structuredClone(e.pose));}
    else if(e.kind==='gravity'){this.gravityOn=e.enabled;this.world.gravity={x:0,y:e.enabled?-this.q(this.spec.gravity?.magnitude):0,z:0};}
    else if(e.kind==='quantity'){this.values.set(e.id,e.value);for(const b of this.spec.bodies){this.updateBody(b.entityId);const v=this.bodies.get(b.entityId)!.linvel();let changed=false;for(const a of ['x','y','z'] as const)if(b.initialVelocity?.[a]===e.id){v[a]=this.scene.dimension!=='3d'&&a==='z'?0:e.value;changed=true;}if(changed)this.bodies.get(b.entityId)!.setLinvel(v,true);}this.world.gravity={x:0,y:this.gravityOn?-this.q(this.spec.gravity?.magnitude):0,z:0};this.rebuildJoints();this.placeHeld();}
    else if(e.kind==='hold'){if(this.held)this.unhold();this.held=e.id;this.heldTarget=e.target;if(this.controllableIds.includes(e.id)){const pose=this.controlTarget(e.id);pose.position={...e.target};this.controlled.set(e.id,pose);}this.bodies.get(e.id)!.setBodyType(this.rapier.RigidBodyType.KinematicPositionBased,true);this.placeHeld();}
    else if(e.kind==='move'){this.heldTarget=e.target;this.placeHeld();}else this.unhold();
  }
  private unhold(){if(this.held){this.placeHeld();if(this.controllableIds.includes(this.held)){this.held=null;this.heldTarget=null;return;}const b=this.bodies.get(this.held)!;b.setBodyType(this.rapier.RigidBodyType.Dynamic,true);b.setLinvel(zero(),true);b.setAngvel(zero(),true);b.resetForces(true);this.held=null;this.heldTarget=null;}}
  private targetTick(time:number){finite(time,MAX_TIME);if(time<0)throw Error('Negative time');return Math.floor(time/DT+1e-7);}
  advanceTo(time:number){this.alive();const target=this.targetTick(time);if(target<this.tick){this.seek(time);return;}while(this.tick<target){while(this.cursor<this.events.length&&this.events[this.cursor].tick<=this.tick)this.apply(this.events[this.cursor++]);for(const b of this.bodies.values()){b.resetForces(false);b.resetTorques(false);}for(const f of this.spec.forces??[]){if(f.body===this.held)continue;const d=norm(f.direction),m=this.q(f.magnitude);this.bodies.get(f.body)!.addForce({x:d.x*m,y:d.y*m,z:this.scene.dimension==='3d'?d.z*m:0},true);}this.applyBuoyancy();this.placeHeld();this.moveSupports();this.world.step();this.tick++;for(const b of this.bodies.values()){vector(b.translation());vector(b.linvel());}}while(this.cursor<this.events.length&&this.events[this.cursor].tick<=this.tick)this.apply(this.events[this.cursor++]);}
  seek(time:number){this.alive();this.targetTick(time);this.world.free();this.build();this.advanceTo(time);}
  reset(){this.alive();this.events=[];this.world.free();this.build();}
  dispose(){if(this.dead)return;this.world.free();this.dead=true;this.bodies.clear();this.colliders.clear();this.joints=[];this.events=[];}
}
