"""Validated data-only scenes and CPU cutouts for Motion Canvas. No AI code execution."""
import hashlib
import math
from pathlib import Path
import numpy as np
from PIL import Image
from core import ROOT, text, safe_id, fingerprint, media_path, url

VERSION='motion-assets-v1'
RENDER_VERSION='motion-canvas-3.17.2-director-v3'
MODEL=ROOT/'.lab-runtime/models/u2netp.onnx'


def has_motion(spec):
    return any(((l['easing']!='hold' and l['from']!=l['to']) or (l.get('keyframes') and len({str(k['pose'])+str(k['opacity']) for k in l['keyframes']})>1)) for s in spec['scenes'] for l in s['layers'])


def timeline(layer):
    d=layer.get('depth',1)
    if isinstance(d,bool) or not isinstance(d,(int,float)) or not math.isfinite(d) or not 0<=d<=1:raise ValueError('Depth phải trong0..1.')
    keys=layer.get('keyframes')
    if keys is None:return
    if not isinstance(keys,list) or not 2<=len(keys)<=4 or keys[0].get('at')!=0 or keys[-1].get('at')!=1:raise ValueError('Keyframes cần2–4 mốc, từ0 đến1.')
    last=-1
    for k in keys:
        if not isinstance(k,dict) or set(k)!={'at','pose','opacity'}:raise ValueError('Keyframe cần at,pose,opacity.')
        at,alpha=k['at'],k['opacity'];state(k['pose'])
        if isinstance(at,bool) or not isinstance(at,(int,float)) or not math.isfinite(at) or not last<at<=1:raise ValueError('Mốc thời gian phải tăng trong0..1.')
        if isinstance(alpha,bool) or not isinstance(alpha,(int,float)) or not math.isfinite(alpha) or not 0<=alpha<=1:raise ValueError('Opacity ngoài0..1.')
        last=at


def state(value):
    if not isinstance(value,dict) or set(value)!={'x','y','size','rotation'}:raise ValueError('Transform cần x,y,size,rotation.')
    for k,lo,hi in [('x',-.9,.9),('y',-.85,.65),('size',.08,.95),('rotation',-45,45)]:
        n=value[k]
        if isinstance(n,bool) or not isinstance(n,(int,float)) or not math.isfinite(n) or not lo<=n<=hi:raise ValueError('Transform ngoài giới hạn: '+k)
    return value


def validate(spec,story):
    if not isinstance(spec,dict) or set(spec)!={'assets','scenes'}:raise ValueError('Kế hoạch cần assets và scenes, không nhận code.')
    assets=spec['assets'];scenes=spec['scenes']
    if not isinstance(assets,list) or not 2<=len(assets)<=6:raise ValueError('Cần 2–6 asset; ưu tiên tái sử dụng.')
    ids={}
    for a in assets:
        if set(a)!={'id','role','prompt'}:raise ValueError('Asset cần id,role,prompt.')
        aid=safe_id(a['id'])
        if aid in ids or a['role'] not in ('background','object','character'):raise ValueError('Asset ID trùng hoặc role sai.')
        text(a['prompt'],'Prompt asset',1800);ids[aid]=a
    if not any(a['role']=='background' for a in assets) or not any(a['role']!='background' for a in assets):raise ValueError('Cần nền và ít nhất một foreground.')
    if not isinstance(scenes,list) or len(scenes)!=len(story['scenes']):raise ValueError('Kế hoạch phải có đủ cảnh trong kịch bản.')
    seen=set()
    for s in scenes:
        if set(s)!={'id','background','layers'} or s['id'] not in {c['id'] for c in story['scenes']} or s['id'] in seen:raise ValueError('Cảnh sai/trùng ID.')
        seen.add(s['id'])
        if ids.get(s['background'],{}).get('role')!='background':raise ValueError('Background tham chiếu không hợp lệ.')
        if not isinstance(s['layers'],list) or not 1<=len(s['layers'])<=5:raise ValueError('Mỗi cảnh cần 1–5 lớp.')
        used=set()
        for layer in s['layers']:
            if not {'asset','from','to','easing'}<=set(layer) or set(layer)-{'asset','from','to','easing','keyframes','depth'} or layer['asset'] not in ids or ids[layer['asset']]['role']=='background' or layer['asset'] in used:raise ValueError('Layer sai tham chiếu/trùng hoặc chứa code.')
            used.add(layer['asset']);state(layer['from']);state(layer['to'])
            timeline(layer)
            if layer['easing'] not in ('linear','smooth','hold'):raise ValueError('Chỉ dùng linear/smooth/hold.')
    return spec


def schema(story):
    def obj(props):return {'type':'object','properties':props,'required':list(props),'additionalProperties':False}
    transform=obj({k:{'type':'number'} for k in ('x','y','size','rotation')})
    asset=obj({'id':{'type':'string'},'role':{'type':'string','enum':['background','object','character']},'prompt':{'type':'string'}})
    layer=obj({'asset':{'type':'string'},'from':transform,'to':transform,'easing':{'type':'string','enum':['linear','smooth','hold']}})
    scene=obj({'id':{'type':'string','enum':[s['id'] for s in story['scenes']]},'background':{'type':'string'},'layers':{'type':'array','minItems':1,'maxItems':5,'items':layer}})
    return obj({'assets':{'type':'array','minItems':2,'maxItems':6,'items':asset},'scenes':{'type':'array','minItems':len(story['scenes']),'maxItems':len(story['scenes']),'items':scene}})


def planner_schema(story):
    """Fixed keys prevent repeated layer IDs at generation time."""
    def obj(props):return {'type':'object','properties':props,'required':list(props),'additionalProperties':False}
    def optional(value):return {'anyOf':[value,{'type':'null'}]}
    transform=obj({k:{'type':'number'} for k in ('x','y','size','rotation')})
    key=obj({'at':{'type':'number'},'pose':transform,'opacity':{'type':'number'}})
    layer=obj({'from':transform,'to':transform,'easing':{'type':'string','enum':['linear','smooth','hold']},'depth':{'type':'number'},'keyframes':optional({'type':'array','minItems':2,'maxItems':4,'items':key})})
    asset=obj({'role':{'type':'string','enum':['object','character']},'prompt':{'type':'string'}})
    slots=['a1','a2','a3','a4','a5']
    return obj({'background':{'type':'string'},'assets':obj({k:asset if k=='a1' else optional(asset) for k in slots}),
        'scenes':obj({s['id']:obj({k:layer if k=='a1' else optional(layer) for k in slots}) for s in story['scenes']})})


def from_planner(value,story,check=True):
    assets=[{'id':'env','role':'background','prompt':value['background']}]
    for aid,a in value['assets'].items():
        if a is not None:assets.append({'id':aid,**a})
    scenes=[{'id':sid,'background':'env','layers':[{'asset':aid,**l} for aid,l in layers.items() if l is not None]} for sid,layers in value['scenes'].items()]
    spec={'assets':assets,'scenes':scenes}
    return validate(spec,story) if check else spec


def ensure_segmenter():
    import requests
    checksum='8e83ca70e441ab06c318d82300c84806'
    if MODEL.exists() and hashlib.md5(MODEL.read_bytes()).hexdigest()==checksum:return MODEL
    MODEL.parent.mkdir(parents=True,exist_ok=True);tmp=MODEL.with_suffix('.part')
    with requests.get('https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx',stream=True,timeout=(20,120)) as r:
        r.raise_for_status();size=0
        with open(tmp,'wb') as f:
            for chunk in r.iter_content(65536):
                size+=len(chunk)
                if size>10_000_000:raise ValueError('Model tách nền vượt giới hạn tải.')
                f.write(chunk)
    if hashlib.md5(tmp.read_bytes()).hexdigest()!=checksum:raise ValueError('Checksum model tách nền không khớp.')
    tmp.replace(MODEL);return MODEL


_segmenter=None
def cutout(source,dest):
    global _segmenter
    import onnxruntime as ort
    if _segmenter is None:
        opts=ort.SessionOptions();opts.intra_op_num_threads=4
        _segmenter=ort.InferenceSession(str(ensure_segmenter()),sess_options=opts,providers=['CPUExecutionProvider'])
    image=Image.open(source).convert('RGB');data=np.asarray(image.resize((320,320)),dtype=np.float32)/255
    data=(data-np.array([.485,.456,.406]))/np.array([.229,.224,.225]);tensor=np.transpose(data,(2,0,1))[None].astype(np.float32)
    mask=np.squeeze(_segmenter.run(None,{_segmenter.get_inputs()[0].name:tensor})[0]);lo,hi=float(mask.min()),float(mask.max())
    if hi-lo<1e-5:raise ValueError('Không tìm thấy foreground để tách nền. Sửa prompt asset và vẽ lại.')
    alpha=Image.fromarray(np.uint8(np.clip((mask-lo)/(hi-lo),0,1)*255)).resize(image.size,Image.Resampling.LANCZOS)
    arr=np.asarray(alpha);coverage=float((arr>100).mean());transparent=float((arr<20).mean())
    if not .015<coverage<.9 or transparent<.08:raise ValueError('Tách nền chưa đạt: cần một vật rõ ràng, nằm trọn trên nền đơn sắc.')
    image=image.convert('RGBA');image.putalpha(alpha)
    bounds=alpha.point(lambda x:255 if x>30 else 0).getbbox()
    if not bounds:raise ValueError('Asset trong suốt hoàn toàn.')
    image=image.crop(bounds);pad=max(8,round(max(image.size)*.025));result=Image.new('RGBA',(image.width+pad*2,image.height+pad*2));result.paste(image,(pad,pad));result.save(dest)
    return {'coverage':round(coverage,3),'transparent':round(transparent,3),'size':list(result.size)}


def payload(p,sid):
    from media import canvas,caption
    if p.get('motionDraft') or p.get('motionPlanError'):raise ValueError('Kế hoạch nháp chưa hợp lệ. Sửa JSON và lưu trước khi preview; không dùng cảnh cũ thay thế.')
    from core import validate_story
    validate_story(p['story'],p['problem'],require_board=p.get('requiresStoryboard',False))
    spec=validate(p.get('motionSpec'),p['story']);scene=next((s for s in spec['scenes'] if s['id']==sid),None)
    if not scene:raise ValueError('Không có cảnh Motion Canvas.')
    needed={scene['background'],*(l['asset'] for l in scene['layers'])};library=p.get('motionAssets',{});assets={}
    for aid in needed:
        if aid not in library or not media_path(p['id'],library[aid]['file']).is_file():raise ValueError('Chưa có asset '+aid+'. Hãy vẽ asset trước.')
        assets[aid]={'url':url(p['id'],library[aid]['file']),'width':library[aid]['width'],'height':library[aid]['height'],'role':next(a['role'] for a in spec['assets'] if a['id']==aid)}
    story_scene=next(s for s in p['story']['scenes'] if s['id']==sid);speaker=next(c['name'] for c in p['story']['characters'] if c['id']==story_scene['speaker'])
    shot=next((s for s in p['story'].get('storyboard',{}).get('shots',[]) if s['id']==sid),None)
    if shot:scene={**scene,'camera':shot['camera'],'transition':shot['transition'],'presentation':'scene'}
    w,h=canvas(p['aspect'],p['quality']);key=fingerprint(story_scene,speaker,w,h,'motion-caption-v1');name='caption-'+key+'.png';path=media_path(p['id'],name)
    if not path.exists():caption(path,speaker,story_scene['dialogue'],w,h)
    with Image.open(path) as overlay:caption_top=overlay.getbbox()[1]
    voice=p.get('assets',{}).get(sid,{}).get('voice')
    tempo=1
    if voice:
        from media import probe
        tempo=max(1,probe(media_path(p['id'],voice['file']))['duration']/max(.1,story_scene['seconds']-.2))
        if tempo>1.28:raise ValueError('Lời thoại dài hơn cảnh. Hãy rút ngắn lời hoặc tăng thời lượng.')
    return {'version':1,'width':w,'height':h,'fps':30,'duration':story_scene['seconds'],'captionTop':caption_top,'audioTempo':tempo,'assets':assets,'scene':scene,'caption':url(p['id'],name),
            'audio':p.get('assets',{}).get(sid,{}).get('voice',{}).get('url'),'notice':'Hoạt hình minh họa · không phải mô phỏng vật lí'}
