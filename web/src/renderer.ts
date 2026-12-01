import type { SimulationRuntime } from './simulation-runtime';
import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { orthographicFrame, worldUnitsForPixels } from './camera';
import { positionAt } from './physics';
import { readableLabelColor } from './labels';
import type { Entity, PhysicsResponse, SceneData, Vector3Data } from './types';

type Label = { sprite: THREE.Sprite; owner: THREE.Object3D; standalone: boolean; ratio: number };
export class PhysicsRenderer {
  private simulation: SimulationRuntime | null = null;
  private jointLines: THREE.LineSegments | null = null;
  private dragPlane = new THREE.Plane();
  private dragRotation:{id:string;x:number;z:number}|null=null;
  onSupportManipulation:()=>void=()=>{};
  private dragPointer: number | null = null;
  onManipulationWarning:(message:string)=>void=()=>{};
  onSimulationError: (error:Error)=>void = ()=>{};
  setSimulation(runtime:SimulationRuntime|null):void {
    this.endDrag(); this.simulation=runtime;
    if(this.jointLines){this.root.remove(this.jointLines);this.jointLines.geometry.dispose();(this.jointLines.material as THREE.Material).dispose();this.jointLines=null;}
    if(runtime){this.jointLines=new THREE.LineSegments(new THREE.BufferGeometry(),new THREE.LineBasicMaterial({color:0xf2d38b}));this.jointLines.frustumCulled=false;this.root.add(this.jointLines);}
  }
  get zoomPercent():number{return Math.round(this.camera.zoom*100);}
  zoomBy(factor:number):void{if(!this.interactionEnabled||!Number.isFinite(factor)||factor<=0)return;this.camera.zoom=THREE.MathUtils.clamp(this.camera.zoom*factor,.4,2);this.camera.updateProjectionMatrix();}
  outsideObservation():string[]{return this.simulation?.outOfBoundsIds()??[];}
  private dragInset():{x:number;y:number}{
    const id=this.simulation?.heldId,object=id?this.meshes.get(id):null;if(!object)return {x:.03,y:.03};
    object.updateWorldMatrix(true,true);const box=new THREE.Box3();object.traverse(child=>{const mesh=child as THREE.Mesh;if(mesh.isMesh&&mesh.geometry)box.union(new THREE.Box3().setFromObject(mesh));});if(box.isEmpty())return {x:.03,y:.03};
    const project=()=>{const center=object.getWorldPosition(new THREE.Vector3()).project(this.camera);let x=0,y=0;for(const a of [box.min.x,box.max.x])for(const b of [box.min.y,box.max.y])for(const c of [box.min.z,box.max.z]){const p=new THREE.Vector3(a,b,c).project(this.camera);x=Math.max(x,Math.abs(p.x-center.x));y=Math.max(y,Math.abs(p.y-center.y));}return {x,y};};
    let extent=project();if(Math.max(extent.x,extent.y)>.85){this.camera.zoom*=.85/Math.max(extent.x,extent.y);this.camera.updateProjectionMatrix();extent=project();}return {x:Math.min(.95,extent.x+.04),y:Math.min(.95,extent.y+.04)};
  }
  private ray(event:PointerEvent,inset={x:0,y:0}):THREE.Raycaster {const r=this.canvas.getBoundingClientRect(),ray=new THREE.Raycaster();ray.setFromCamera(new THREE.Vector2(THREE.MathUtils.clamp((event.clientX-r.left)/r.width*2-1,-1+inset.x,1-inset.x),THREE.MathUtils.clamp(1-(event.clientY-r.top)/r.height*2,-1+inset.y,1-inset.y)),this.camera);return ray;}
  private startDrag=(event:PointerEvent):void=>{
    if(!this.interactionEnabled||!this.simulation||event.button!==0)return;
    const ids=this.simulation.interactiveIds,objects=ids.map(id=>this.meshes.get(id)).filter((o):o is THREE.Object3D=>!!o);
    const hit=this.ray(event).intersectObjects(objects,true).find(h=>!(h.object instanceof THREE.Sprite));if(!hit)return;
    const id=ids.find(id=>{const root=this.meshes.get(id)!;let o:THREE.Object3D|null=hit.object;while(o){if(o===root)return true;o=o.parent;}return false;});if(!id)return;
    event.stopImmediatePropagation();event.preventDefault();this.orbit.enabled=false;
    if(this.simulation.controllableIds.includes(id)){this.onSupportManipulation();if(event.shiftKey)this.dragRotation={id,x:event.clientX,z:this.simulation.controlTarget(id).rotation.z};}
    try{this.simulation.hold(id);}catch(error){this.onManipulationWarning((error as Error).message);this.orbit.enabled=this.interactionEnabled&&this.mode==='3d';return;}this.dragPointer=event.pointerId;this.canvas.setPointerCapture(event.pointerId);
    const p=this.simulation.state(id)!.position;
    this.dragPlane.setFromNormalAndCoplanarPoint(this.response?.scene?.dimension==='3d'?this.camera.getWorldDirection(new THREE.Vector3()):new THREE.Vector3(0,0,1),new THREE.Vector3(p.x,p.y,p.z));
  };
  private moveDrag=(event:PointerEvent):void=>{
    if(this.dragPointer!==event.pointerId||!this.simulation)return;event.stopImmediatePropagation();
    try{
      if(this.dragRotation){const d=this.dragRotation,target=this.simulation.controlTarget(d.id);target.rotation.z=Math.max(-Math.PI,Math.min(Math.PI,d.z+(event.clientX-d.x)*.01));this.simulation.setControlledPose(d.id,target);return;}
      const p=this.ray(event,this.dragInset()).ray.intersectPlane(this.dragPlane,new THREE.Vector3());if(p)this.simulation.moveHeld(p);
    }catch(error){this.onManipulationWarning((error as Error).message);this.endDrag();}
  };
  private endDrag=():void=>{this.dragRotation=null;if(this.dragPointer!==null){const id=this.dragPointer;this.dragPointer=null;if(this.canvas.hasPointerCapture(id))this.canvas.releasePointerCapture(id);try{this.simulation?.release();}catch(error){this.onManipulationWarning((error as Error).message);}}this.orbit.enabled=this.interactionEnabled&&this.mode==='3d'&&!!this.response?.scene;};
  readonly canvas: HTMLCanvasElement;
  private readonly renderer: THREE.WebGLRenderer;
  private readonly world = new THREE.Scene();
  private readonly camera = new THREE.OrthographicCamera(-1, 1, 1, -1, .01, 10000);
  private readonly orbit: OrbitControls;
  private readonly root = new THREE.Group();
  private readonly meshes = new Map<string, THREE.Object3D>();
  private readonly labels: Label[] = [];
  private response: PhysicsResponse | null = null;
  private mode: '2d' | '3d' = '2d';
  private depth = .5;
  private shadowSize = 1;
  private readonly shadow: THREE.DirectionalLight;
  private disposed = false;
  private interactionEnabled = true;
  private loadRevision = 0;
  private modelRequest: AbortController | null = null;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: 'high-performance' });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.35;
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    this.world.background = new THREE.Color('#102737');
    this.world.add(this.root, new THREE.HemisphereLight('#e7f7ff', '#284350', 2.2));
    this.shadow = new THREE.DirectionalLight('#fff1da', 4);
    this.shadow.castShadow = true;
    this.shadow.shadow.mapSize.set(1024, 1024);
    this.shadow.shadow.bias = -.0003;
    const fill = new THREE.DirectionalLight('#8ab8ff', 2);
    fill.position.set(-12, 6, -5);
    this.world.add(this.shadow, this.shadow.target, fill);
    this.orbit = new OrbitControls(this.camera, canvas);
    this.orbit.enableDamping = true;
    this.orbit.enablePan = false;
    this.orbit.enableZoom = false;
    this.orbit.minPolarAngle = .15;
    this.orbit.maxPolarAngle = Math.PI - .15;
    this.orbit.enabled = false;
    canvas.addEventListener('pointerdown',this.startDrag,true);canvas.addEventListener('pointermove',this.moveDrag,true);canvas.addEventListener('pointerup',this.endDrag,true);canvas.addEventListener('pointercancel',this.endDrag,true);canvas.addEventListener('lostpointercapture',this.endDrag);
    this.resize();
  }
  setMode(mode: '2d' | '3d'): void { if (this.disposed || mode === this.mode) return; this.mode = mode; if(this.response?.scene?.dimension==='3d')this.frameCamera(this.response.scene);else if (this.response) void this.load(this.response); }
  setInteractionEnabled(enabled: boolean): void {
    if(!enabled)this.endDrag();
    this.interactionEnabled = enabled;
    this.orbit.enabled = !this.disposed && enabled && this.mode === '3d' && Boolean(this.response?.scene);
  }
  resetView(): void { if (this.response?.scene) this.frameCamera(this.response.scene); }
  async load(response: PhysicsResponse): Promise<void> {
    if (this.disposed) return;
    const revision=++this.loadRevision;this.modelRequest?.abort();this.modelRequest=null;
    const scene = response.scene;
    let loaded:Awaited<ReturnType<GLTFLoader['parseAsync']>>|null=null;
    const bound=new Map<string,THREE.Object3D>();
    if(scene?.dimension==='3d'){
      const asset=response.blender;
      if(!asset||!/^\/api\/blender\/models\/[A-Za-z0-9-]{1,64}$/.test(asset.url))throw Error('Scene 3D chưa có model Blender hợp lệ.');
      const controller=new AbortController();this.modelRequest=controller;
      try{
        const result=await fetch(asset.url,{signal:controller.signal});if(!result.ok)throw Error('Không tải được model Blender đã lưu. Hãy dựng lại model từ JSON.');
        loaded=await new GLTFLoader().parseAsync(await result.arrayBuffer(),'');
      }finally{if(this.modelRequest===controller)this.modelRequest=null;}
      if(this.disposed||revision!==this.loadRevision){disposeObject(loaded.scene);return;}
      let duplicate=false;
      loaded.scene.traverse(object=>{if(typeof object.userData.physicsId==='string'){if(bound.has(object.userData.physicsId))duplicate=true;bound.set(object.userData.physicsId,object);}const mesh=object as THREE.Mesh;if(mesh.isMesh){mesh.castShadow=true;mesh.receiveShadow=true;}});
      if(duplicate||bound.size!==scene.entities.length||scene.entities.some(e=>!bound.has(e.id))){disposeObject(loaded.scene);throw Error('ID của model Blender không khớp timeline cảnh.');}
    }
    this.clear(); this.response = response;
    if (!scene) { this.orbit.enabled = false; return; }
    if(scene.dimension==='3d')this.mode='3d';
    this.depth = Math.max(.08, (scene.bounds.xMax - scene.bounds.xMin) * .035);
    this.frameCamera(scene); this.addGround(scene);this.addBounds(scene);
    if(scene.dimension==='3d'){
      this.root.add(loaded!.scene);
      for(const entity of scene.entities){const object=bound.get(entity.id)!;object.userData.labelLift=(entity.dimensions?.y??0)/2;this.meshes.set(entity.id,object);object.position.copy(toVector(positionAt(entity,0,scene.groundY)));if(entity.label)this.addLabel(entity.label,entity.color,object,entity.shape==='text');if(entity.trail&&entity.motion.kind!=='static')this.addTrail(entity,scene);}
      this.styleFluids(response);this.modelRequest=null;return;
    }
    for (const entity of scene.entities) {
      const object = this.createEntity(entity);
      object.position.copy(toVector(positionAt(entity, 0, scene.groundY)));
      this.meshes.set(entity.id, object); this.root.add(object);
      if (entity.trail && entity.motion.kind !== 'static') this.addTrail(entity, scene);
    }
    this.styleFluids(response);
  }
  private styleFluids(response:PhysicsResponse):void{
    for(const fluid of response.simulation?.fluids??[]){const object=this.meshes.get(fluid.entityId),e=response.scene?.entities.find(e=>e.id===fluid.entityId);if(!object||!e)continue;object.traverse(child=>{const mesh=child as THREE.Mesh;if(mesh.isMesh){for(const material of Array.isArray(mesh.material)?mesh.material:[mesh.material]){material.transparent=true;material.opacity=.2;material.depthWrite=false;material.needsUpdate=true;}}});const d=e.dimensions??{x:e.size,y:e.height??e.size,z:0},p=e.position,y=p.y+d.y/2;const points=response.scene?.dimension==='3d'?[[-d.x/2,y,-(d.z??0)/2],[d.x/2,y,-(d.z??0)/2],[d.x/2,y,(d.z??0)/2],[-d.x/2,y,(d.z??0)/2],[-d.x/2,y,-(d.z??0)/2]]:[[-d.x/2,y,0],[d.x/2,y,0]];this.root.add(new THREE.Line(new THREE.BufferGeometry().setFromPoints(points.map(([x,yy,z])=>new THREE.Vector3(x+p.x,yy,z+(p.z??0)))),new THREE.LineBasicMaterial({color:'#76deef'})));}
  }
  renderAt(time: number): void {
    if (this.disposed) return;
    const scene = this.response?.scene;
    if(this.simulation)try{this.simulation.advanceTo(time);}catch(e){this.onSimulationError(e as Error);this.setSimulation(null);}
    if(this.jointLines&&this.simulation){const points=this.simulation.jointSegments().flatMap(j=>[j.a.x,j.a.y,j.a.z,j.b.x,j.b.y,j.b.z]);this.jointLines.geometry.setAttribute('position',new THREE.Float32BufferAttribute(points,3));}
    if (scene) for (const entity of scene.entities) {const object=this.meshes.get(entity.id);if(object){const state=this.simulation?.state(entity.id);if(state){object.position.set(state.position.x,state.position.y,state.position.z);object.quaternion.set(state.rotation.x,state.rotation.y,state.rotation.z,state.rotation.w);continue;}object.position.copy(toVector(positionAt(entity, time, scene.groundY)));{const r=entity.rotation,v=entity.angularVelocity;object.rotation.set((r?.x??0)+(v?.x??0)*time,(r?.y??0)+(v?.y??0)*time,(r?.z??0)+(v?.z??0)*time,'XYZ');}}}
    if (this.orbit.enabled) this.orbit.update();
    this.placeLabels(); this.renderer.render(this.world, this.camera);
  }
  resize(): void {
    if (this.disposed) return;
    this.renderer.setSize(Math.max(1, this.canvas.clientWidth), Math.max(1, this.canvas.clientHeight), false);
    if (this.response?.scene) this.frameCamera(this.response.scene);
  }
  dispose(): void {
    if (this.disposed) return;
    this.setSimulation(null);
    this.canvas.removeEventListener('pointerdown',this.startDrag,true);this.canvas.removeEventListener('pointermove',this.moveDrag,true);this.canvas.removeEventListener('pointerup',this.endDrag,true);this.canvas.removeEventListener('pointercancel',this.endDrag,true);this.canvas.removeEventListener('lostpointercapture',this.endDrag);
    this.cancelPendingLoad();
    this.disposed = true; this.response = null; this.clear(); this.orbit.dispose();
    this.shadow.shadow.dispose(); this.world.clear(); this.renderer.dispose(); this.renderer.forceContextLoss();
  }
  cancelPendingLoad():void {this.loadRevision++;this.modelRequest?.abort();this.modelRequest=null;}
  private clear(): void {
    this.meshes.clear(); this.labels.length = 0;
    for (const child of [...this.root.children]) {
      child.traverse(object => {
        const mesh = object as THREE.Mesh; mesh.geometry?.dispose();
        const materials = Array.isArray(mesh.material) ? mesh.material : mesh.material ? [mesh.material] : [];
        for (const material of materials) { if (object instanceof THREE.Sprite) object.material.map?.dispose(); material.dispose(); }
      }); this.root.remove(child);
    }
  }
  private frameCamera(scene: SceneData): void {
    const frame = orthographicFrame(scene.bounds, Math.max(1, this.canvas.clientWidth) / Math.max(1, this.canvas.clientHeight));
    const real3d=scene.dimension==='3d';
    const diagonal = real3d?Math.hypot(scene.bounds.xMax-scene.bounds.xMin,scene.bounds.yMax-scene.bounds.yMin,(scene.bounds.zMax??0)-(scene.bounds.zMin??0)):Math.hypot(frame.width,frame.height);
    // Fit the bounding sphere at every orbit angle, not just the initial front view.
    const width = this.mode === '3d' ? real3d?diagonal*1.05:Math.max(frame.width, diagonal * 1.2) : frame.width;
    const height = this.mode === '3d' ? real3d?diagonal*1.05:Math.max(frame.height, diagonal * 1.2) : frame.height;
    const aspect = Math.max(1, this.canvas.clientWidth) / Math.max(1, this.canvas.clientHeight);
    const h = Math.max(height, width / aspect), w = h * aspect;
    this.camera.left = -w / 2; this.camera.right = w / 2; this.camera.top = h / 2; this.camera.bottom = -h / 2;
    this.camera.zoom = 1; this.camera.far = Math.max(1000, diagonal * 20);
    const centerZ=scene.dimension==='3d'?((scene.bounds.zMin??0)+(scene.bounds.zMax??0))/2:0;
    this.orbit.target.set(frame.centerX, frame.centerY, centerZ);
    const distance = Math.max(10, diagonal * 3);
    this.camera.position.set(frame.centerX + (this.mode === '3d' ? distance * .5 : 0), frame.centerY + (this.mode === '3d' ? distance * .3 : 0), centerZ+distance);
    this.camera.lookAt(this.orbit.target); this.camera.updateProjectionMatrix();
    this.orbit.enabled = this.mode === '3d' && this.interactionEnabled; this.orbit.minZoom = .4; this.orbit.maxZoom = 2;
    this.shadow.position.set(frame.centerX - diagonal, frame.centerY + diagonal, diagonal);
    this.shadow.target.position.copy(this.orbit.target); this.shadowSize = diagonal;
    Object.assign(this.shadow.shadow.camera, { left: -diagonal, right: diagonal, top: diagonal, bottom: -diagonal, far: diagonal * 6 });
    this.shadow.shadow.camera.updateProjectionMatrix();
    this.world.background = new THREE.Color(this.mode === '3d' ? '#102737' : '#07131f');
  }
  private addBounds(scene:SceneData):void{
    const b=scene.bounds,material=new THREE.LineBasicMaterial({color:'#55aaa8',transparent:true,opacity:.38,depthWrite:false});let object:THREE.Object3D;
    if(scene.dimension==='3d'){const geometry=new THREE.BoxGeometry(b.xMax-b.xMin,b.yMax-b.yMin,(b.zMax??5)-(b.zMin??-5)),edges=new THREE.EdgesGeometry(geometry);geometry.dispose();object=new THREE.LineSegments(edges,material);object.position.set((b.xMax+b.xMin)/2,(b.yMax+b.yMin)/2,((b.zMax??5)+(b.zMin??-5))/2);}
    else object=new THREE.Line(new THREE.BufferGeometry().setFromPoints([[b.xMin,b.yMin],[b.xMax,b.yMin],[b.xMax,b.yMax],[b.xMin,b.yMax],[b.xMin,b.yMin]].map(([x,y])=>new THREE.Vector3(x,y,-.02))),material);
    object.name='observation-boundary';this.root.add(object);
  }
  private addGround(scene: SceneData): void {
    if (scene.groundY === null) return;
    const points = [new THREE.Vector3(scene.bounds.xMin, scene.groundY, -.05), new THREE.Vector3(scene.bounds.xMax, scene.groundY, -.05)];
    this.root.add(new THREE.Line(new THREE.BufferGeometry().setFromPoints(points), new THREE.LineBasicMaterial({ color: '#718f9d' })));
    if (this.mode === '3d') {
      const real3d=scene.dimension==='3d';
      const floor = new THREE.Mesh(new THREE.PlaneGeometry(real3d?scene.bounds.xMax-scene.bounds.xMin:this.shadowSize * 2, real3d?(scene.bounds.zMax??1)-(scene.bounds.zMin??-1):this.depth * 18), new THREE.MeshStandardMaterial({ color: '#274654', roughness: .9 }));
      floor.rotation.x = -Math.PI / 2; floor.position.set((scene.bounds.xMin + scene.bounds.xMax) / 2, scene.groundY - (real3d?.001:this.depth * .015), real3d?((scene.bounds.zMin??-1)+(scene.bounds.zMax??1))/2:-this.depth * 4);
      floor.receiveShadow = true; this.root.add(floor);
    }
  }
  private createEntity(entity: Entity): THREE.Object3D {
    let object: THREE.Object3D;
    const solid = !['text', 'line', 'polyline'].includes(entity.shape);
    if (solid) {
      const material = this.mode === '3d' ? new THREE.MeshPhysicalMaterial({ color: entity.color, roughness: .32, metalness: .08, clearcoat: .32, clearcoatRoughness: .35 }) : new THREE.MeshBasicMaterial({ color: entity.color });
      let geometry: THREE.BufferGeometry;
      if (entity.shape === 'sphere') geometry = this.mode === '3d' ? new THREE.SphereGeometry(entity.size, 40, 24) : new THREE.CircleGeometry(entity.size, 48);
      else if (entity.shape === 'box') geometry = this.mode === '3d' ? new THREE.BoxGeometry(entity.size, entity.height ?? entity.size, this.depth) : new THREE.PlaneGeometry(entity.size, entity.height ?? entity.size);
      else geometry = this.mode === '3d' ? new THREE.CylinderGeometry(entity.size, entity.size, entity.height ?? 1, 40) : new THREE.CircleGeometry(entity.size, 48);
      const mesh = new THREE.Mesh(geometry, material); mesh.castShadow = this.mode === '3d'; mesh.receiveShadow = true; object = mesh;
      if (entity.shape === 'cylinder' && this.mode === '2d') object.scale.y = (entity.height ?? 1) / (entity.size * 2);
    } else if (entity.shape === 'text') object = new THREE.Group();
    else object = new THREE.Line(new THREE.BufferGeometry().setFromPoints((entity.points ?? []).map(toVector)), new THREE.LineBasicMaterial({ color: entity.color }));
    if (entity.label || entity.shape === 'text') this.addLabel(entity.label || entity.id, entity.color, object, entity.shape === 'text');
    return object;
  }
  private addLabel(text: string, color: string, owner: THREE.Object3D, standalone: boolean): void {
    const canvas = document.createElement('canvas'), context = canvas.getContext('2d')!;
    context.font = '600 30px "Segoe UI", sans-serif'; const measured = Math.min(720, Math.max(70, context.measureText(text).width + 24));
    canvas.width = Math.ceil(measured); canvas.height = 48;
    context.font = '600 30px "Segoe UI", sans-serif'; context.fillStyle = '#07131fe8'; context.fillRect(0, 0, canvas.width, 48);
    context.fillStyle = readableLabelColor(color); context.fillText(text, 12, 34, measured - 24);
    const texture = new THREE.CanvasTexture(canvas); texture.colorSpace = THREE.SRGBColorSpace;
    const sprite = new THREE.Sprite(new THREE.SpriteMaterial({ map: texture, transparent: true, depthTest: false, toneMapped: false }));
    sprite.renderOrder = 20; this.root.add(sprite); this.labels.push({ sprite, owner, standalone, ratio: measured / 48 });
  }
  private placeLabels(): void {
    const width = this.canvas.clientWidth, height = this.canvas.clientHeight; if (!width || !height) return;
    this.world.updateMatrixWorld(true); this.camera.updateMatrixWorld();
    const placed: Array<{x:number;y:number;w:number;h:number}> = [];
    const unit = worldUnitsForPixels((this.camera.top - this.camera.bottom) / this.camera.zoom, height, 1);
    for (const label of this.labels) {
      const world=label.owner.getWorldPosition(new THREE.Vector3());
      const real3d=this.response?.scene?.dimension==='3d';
      if(real3d&&!label.standalone)world.y+=label.owner.userData.labelLift??0;
      const anchor = world.project(this.camera);
      const h = Math.min(30, height * .065), w = Math.min(label.ratio * h, width - 20);
      const ax = (anchor.x + 1) * width / 2, ay = (1 - anchor.y) * height / 2;
      let best = { x: 0, y: 0, score: Infinity };
      for (const dy of label.standalone ? [0, -h, h, -h*2, h*2] : real3d?[-h,-h*2,-h*3]:[-h*1.5, h*1.5, -h*2.7, h*2.7, 0]) {
        for (const dx of [0, w * .55, -w * .55]) {
          const x = THREE.MathUtils.clamp(ax + dx, w / 2 + 6, width - w / 2 - 6), y = THREE.MathUtils.clamp(ay + dy, h / 2 + 6, height - h / 2 - 6);
          const overlap = placed.reduce((sum, p) => sum + Math.max(0, (w+p.w)/2-Math.abs(x-p.x)) * Math.max(0,(h+p.h)/2-Math.abs(y-p.y)), 0);
          const score = overlap * 1000 + Math.hypot(x-ax,y-ay); if (score < best.score) best = {x,y,score};
        }
      }
      placed.push({ x:best.x,y:best.y,w,h });
      label.sprite.scale.set(w * unit, h * unit, 1);
      label.sprite.position.copy(new THREE.Vector3(best.x / width * 2 - 1, 1 - best.y / height * 2, anchor.z).unproject(this.camera));
    }
  }
  private addTrail(entity: Entity, scene: SceneData): void {
    const points = Array.from({ length: 121 }, (_, i) => toVector(positionAt(entity, scene.duration * i / 120, scene.groundY)));
    this.root.add(new THREE.Line(new THREE.BufferGeometry().setFromPoints(points), new THREE.LineBasicMaterial({ color: entity.color, transparent: true, opacity: .3 })));
  }
}
function toVector(v: Vector3Data): THREE.Vector3 { return new THREE.Vector3(v.x, v.y, v.z ?? 0); }
function disposeObject(root:THREE.Object3D):void {root.traverse(object=>{const mesh=object as THREE.Mesh;mesh.geometry?.dispose();const materials=Array.isArray(mesh.material)?mesh.material:mesh.material?[mesh.material]:[];for(const material of materials)material.dispose();});}
