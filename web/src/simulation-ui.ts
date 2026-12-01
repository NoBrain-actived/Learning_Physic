import {Euler,Quaternion} from 'three';
import type {PhysicsResponse} from './types';
import type {SimulationRuntime} from './simulation-runtime';
const node=<K extends keyof HTMLElementTagNameMap>(tag:K,text='')=>{const n=document.createElement(tag);n.textContent=text;return n;};
export class SimulationPanel {
 private response:PhysicsResponse|null=null;private runtime:SimulationRuntime|null=null;private revision=0;private busy=false;
 constructor(private panel:HTMLElement,private content:HTMLElement,private attach:(r:SimulationRuntime|null)=>void,private error:(s:string)=>void,private play:()=>void=()=>{}){}
 clear(){this.revision++;this.attach(null);this.runtime?.dispose();this.runtime=null;this.content.replaceChildren();this.panel.hidden=true;}
 setBusy(busy:boolean){this.busy=busy;for(const n of this.content.querySelectorAll<HTMLInputElement|HTMLButtonElement|HTMLSelectElement>('input,button,select'))n.disabled=busy||n.dataset.readonly==='true';}
 reset(){if(this.runtime&&this.response){this.runtime.reset();this.controls(this.response);}}
 show(response:PhysicsResponse){
  this.clear();this.response=response;const spec=response.simulation,scene=response.scene;if(!spec||!scene)return;
  this.panel.hidden=false;(this.panel as HTMLDetailsElement).open=true;const revision=this.revision;
  this.content.append(node('p','Thí nghiệm thay đổi trạng thái vật. Lời giải phía dưới vẫn là của đề gốc. Đơn vị cảnh: m, s.'));
  this.content.append(node('p','Giá trị và trích dẫn được kiểm tra bằng code; hình học, điểm neo, mô hình và tính đúng đắn toàn bộ bài vẫn cần giáo viên kiểm tra. Mặc định thiếu: vận tốc, ma sát, độ nảy, cản = 0; không có trọng lực nếu chưa khai báo.'));
  const assumptions=[...response.assumptions,...spec.assumptions??[],...spec.quantities.filter(q=>q.source.kind==='assumption').map(q=>`${q.label}: ${q.source.kind==='assumption'?q.source.reason:''}`)];
  const ul=node('ul');for(const s of assumptions)ul.append(node('li',s));this.content.append(ul);
  const sources=node('details');sources.append(node('summary','Nguồn dữ kiện'));for(const q of spec.quantities)sources.append(node('p',`${q.label} = ${q.value} ${q.unit} · ${q.source.kind==='given'?`Đề: “${q.source.quote}”`:`Giả định: ${q.source.reason}`}`));this.content.append(sources);
  for(const b of spec.bodies)this.content.append(node('p',`${b.entityId}: ${b.type}; collider ${b.collider??'auto'}${b.collider&&b.collider!=='auto'?' (proxy cần kiểm tra)':''}.`));
  const consent=node('input');consent.type='checkbox';const label=node('label',' Tôi đã kiểm tra mô hình và chấp nhận các giả định trên.');label.prepend(consent);this.content.append(label);
  const start=node('button','Bắt đầu thí nghiệm');start.type='button';this.content.append(start);
  start.onclick=async()=>{if(this.busy)return;if(!consent.checked){this.error('Cần kiểm tra và chấp nhận mô hình trước khi chạy.');return;}start.disabled=true;
   try{const {SimulationRuntime}=await import('./simulation-runtime');if(revision!==this.revision)return;const runtime=await SimulationRuntime.create(spec,scene);if(revision!==this.revision){runtime.dispose();return;}if(this.busy){runtime.dispose();start.disabled=true;return;}this.runtime=runtime;this.attach(runtime);this.controls(response);}
   catch(e){if(revision===this.revision){start.disabled=false;this.error(`Không thể chạy mô hình: ${(e as Error).message}`);}}
  };
 }
 private controls(response:PhysicsResponse){
  const spec=response.simulation!,r=this.runtime!;this.content.replaceChildren(node('p',spec.fluids?.length?'Giữ chuột trái trên khối để kéo/nhấn chìm, thả chuột đặt vận tốc ban đầu về 0 và để vật phản ứng với lực nổi. Bể và mặt nước được giữ cố định trong mô hình này.':'Vật động: giữ chuột trái để dừng/kéo riêng vật đó; thả chuột đặt vận tốc vật về 0. Mặt đỡ được điều khiển theo tốc độ giới hạn, không bị biến thành vật rơi khi thả chuột. Khi sửa vận tốc, giá trị được áp dụng ngay tại thời điểm hiện tại.'));
  if(spec.fluids?.length)this.content.append(node('p','Mô hình nước đứng yên: lực nổi = ρ nước × g × thể tích chìm, tác dụng tại tâm phần chìm. Không sóng, nước bắn hay dòng chảy; bể không di chuyển. Cản tuyến tính/giảm chấn nếu có là giả định, không phải dữ kiện đo. Khối có thể nghiêng; tỉ lệ nổi tính theo thể tích, không luôn bằng chiều cao chìm.'));
  if(spec.gravity){const input=node('input');input.type='checkbox';input.checked=r.gravityEnabled;input.dataset.gravity='true';const l=node('label',' Bật trọng lực');l.prepend(input);input.onchange=()=>this.safe(()=>r.setGravityEnabled(input.checked));this.content.append(l);}
  for(const q of spec.quantities){const input=node('input');input.type='number';input.dataset.quantity=q.id;if(spec.bodies.some(b=>b.depth===q.id)){input.dataset.readonly='true';input.disabled=true;input.title='Độ sâu hình học cố định; cần dựng lại project để sửa.';}input.value=String(r.quantityValue(q.id));input.step='any';input.setAttribute('aria-label',q.label);const label=node('label',`${q.label} (${q.unit}) `);label.append(input);input.onchange=()=>this.safe(()=>{if(input.value.trim()==='')throw Error('Thiếu giá trị');r.setQuantity(q.id,Number(input.value));});this.content.append(label);}
  if(r.controllableIds.length){
   this.content.append(node('p','Mặt đỡ: kéo chuột để di chuyển; giữ Shift và kéo ngang để xoay quanh trục Z. Có thể đặt góc bên dưới. Mặt đỡ di chuyển tối đa 2 m/s, xoay tối đa 60°/s; bộ giải tiếp xúc quyết định hộp trượt, đứng yên hay rơi. Thí nghiệm tiếp tục đến 60 s, không lặp sau thời lượng video gốc.'));
   const select=node('select');select.setAttribute('aria-label','Vật điều khiển');for(const id of r.controllableIds){const option=node('option',response.scene?.entities.find(e=>e.id===id)?.label||id);option.value=id;select.append(option);}this.content.append(select);
   const fields=node('div');this.content.append(fields);
   const draw=()=>{fields.replaceChildren();const id=select.value;
    for(const kind of ['position','rotation'] as const)for(const axis of ['x','y','z'] as const){if(response.scene?.dimension!=='3d'&&(kind==='position'?axis==='z':axis!=='z'))continue;const input=node('input');input.type='number';input.step=kind==='rotation'?'1':'0.1';input.dataset.support=id;input.dataset.pose=kind;input.dataset.axis=axis;input.setAttribute('aria-label',`${kind==='rotation'?'Góc':'Vị trí'} ${axis.toUpperCase()} · ${id}`);if(kind==='rotation'){input.min='-180';input.max='180';}const label=node('label',`${kind==='rotation'?'Góc':'Vị trí'} ${axis.toUpperCase()} (${kind==='rotation'?'°':'m'}) `);label.append(input);fields.append(label);input.onchange=()=>this.safe(()=>{if(!input.value.trim())throw Error('Thiếu giá trị');const target=r.controlTarget(id);target[kind][axis]=Number(input.value)*(kind==='rotation'?Math.PI/180:1);r.setControlledPose(id,target);this.play();});}
    this.update();this.setBusy(this.busy);
   };select.onchange=draw;draw();
  }
  const reset=node('button','Khôi phục đề gốc');reset.type='button';reset.onclick=()=>{this.attach(null);r.reset();this.attach(r);this.controls(response);};
  const stop=node('button','Thoát thí nghiệm');stop.type='button';stop.onclick=()=>this.show(response);this.content.append(reset,stop);for(const b of spec.bodies){const out=node('output');out.dataset.body=b.entityId;out.style.display='block';this.content.append(out);}this.setBusy(this.busy);this.update();
 }
 update(){if(!this.runtime)return;for(const input of this.content.querySelectorAll<HTMLInputElement>('input[data-support]'))if(document.activeElement!==input){const target=this.runtime.controlTarget(input.dataset.support!);const kind=input.dataset.pose as 'position'|'rotation',axis=input.dataset.axis as 'x'|'y'|'z';input.value=String(Number((target[kind][axis]*(kind==='rotation'?180/Math.PI:1)).toFixed(4)));}for(const input of this.content.querySelectorAll<HTMLInputElement>('input[data-quantity]'))if(document.activeElement!==input)input.value=String(this.runtime.quantityValue(input.dataset.quantity!));const gravity=this.content.querySelector<HTMLInputElement>('input[data-gravity]');if(gravity)gravity.checked=this.runtime.gravityEnabled;for(const n of this.content.querySelectorAll<HTMLOutputElement>('output[data-body]')){const id=n.dataset.body!,s=this.runtime.state(id);if(s)n.textContent=`${id}: x=${s.position.x.toFixed(3)} m · y=${s.position.y.toFixed(3)} m · v=${Math.hypot(s.velocity.x,s.velocity.y,s.velocity.z).toFixed(3)} m/s${this.runtime.fluidState(id)?(()=>{const f=this.runtime!.fluidState(id)!;return ' · m='+f.mass.toFixed(3)+' kg · chìm='+(f.fraction*100).toFixed(1)+'% · F_A='+f.buoyancy.toFixed(2)+' N';})():''}${this.runtime.controllableIds.includes(id)?' · góc Z='+new Euler().setFromQuaternion(new Quaternion(s.rotation.x,s.rotation.y,s.rotation.z,s.rotation.w),'XYZ').z.toFixed(3)+' rad':''}${this.runtime.heldId===id?' · ĐANG GIỮ':''}`;}}
 private safe(action:()=>void){try{action();}catch(e){this.error((e as Error).message);}}
}
