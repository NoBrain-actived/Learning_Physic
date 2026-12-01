"""Cached local artwork -> validated Motion Canvas layers -> existing montage."""
import json
from pathlib import Path
from PIL import Image
import models,media,motion_assets as motion
from core import ROOT,settings,visual_style,fingerprint,save_project,load_project,media_path,url,validate_story,write


def invalidate(p):
    for a in p.get('assets',{}).values():a.pop('video',None)
    p['exports']=[]


def plan(p,work,progress,force=False):
    story=validate_story(p['story'],p['problem'],require_board=p.get('requiresStoryboard',False))
    if (p.get('motionDraft') or p.get('motionPlanError')) and not force:raise ValueError('Kế hoạch AI chưa hợp lệ. Sửa JSON nháp và Lưu chuyển động, hoặc chủ động tạo lại kế hoạch; không tự gọi AI.')
    if p.get('motionSpec') and not force:
        motion.validate(p['motionSpec'],story)
        if not animated(p['motionSpec'],story):raise ValueError('Kế hoạch AI chỉ có ảnh đứng yên. Chỉnh timeline/camera rồi lưu; không tự sinh chuyển động vật lí thay thế.')
        variety(p['motionSpec'],story)
        return
    instruction=Path(__file__).with_name('motion-planner.txt').read_text(encoding='utf-8')
    progress('Model biên kịch đang chuyển storyboard thành timeline; dùng slot WRITER…')
    brief={**story,'scenes':[{k:s[k] for k in ('id','title','seconds','speaker','dialogue')} for s in story['scenes']]}
    try:
        wire=models.json_model(instruction,json.dumps({'problem':p['problem'],'story':brief},ensure_ascii=False,separators=(',',':')),motion.planner_schema(story),work,progress,
            system_prompt=visual_style(p.get('systemPrompt')),prefix='motion')
        spec=motion.from_planner(wire,story,check=False)
    except (KeyError,TypeError,AttributeError):
        p['motionPlanError']='WRITER: cấu trúc timeline sai schema. Bản gốc lưu ở motion-raw.txt; không tự gọi lại.';save_project(p);raise ValueError(p['motionPlanError'])
    except ValueError as error:
        p['motionPlanError']=str(error);save_project(p);raise
    try:
        motion.validate(spec,story)
        if not animated(spec,story):raise ValueError('AI chưa tạo chuyển động: tất cả layer/camera đứng yên. Sửa JSON; không tự gọi lại model.')
        variety(spec,story)
    except ValueError as error:
        p['motionDraft']=spec;p['motionPlanError']=str(error);save_project(p);raise
    update(p,spec);save_project(p)


def update(p,spec):
    before={a['id']:a for a in p.get('motionSpec',{}).get('assets',[])}
    p['motionAssets']={a['id']:p.get('motionAssets',{})[a['id']] for a in spec['assets']
        if a['id'] in p.get('motionAssets',{}) and a==before.get(a['id'])}
    if spec!=p.get('motionSpec'):invalidate(p)
    p['motionSpec']=spec
    p.pop('motionDraft',None);p.pop('motionPlanError',None)


def animated(spec,story):
    return motion.has_motion(spec) or any(s['camera']['from']!=s['camera']['to'] for s in story.get('storyboard',{}).get('shots',[]))


def variety(spec,story):
    if not story.get('storyboard'):return
    shots={s['id']:s for s in story['storyboard']['shots']}
    signatures={fingerprint(s['layers'],shots[s['id']]['camera']) for s in spec['scenes']}
    if len(signatures)<3:raise ValueError('Timeline lặp cùng bố cục/chuyển động. Cần ít nhất3 nhịp hình ảnh khác nhau; sửa storyboard/timeline, không tự gọi lại AI.')


def artwork(p,work,progress,selected=None,force=False):
    spec=motion.validate(p.get('motionSpec'),p['story']);cfg=settings()['image'].copy()
    provider=p.get('assetProvider','local')
    if provider not in ('local','api'):raise ValueError('Nguồn asset không hợp lệ.')
    cfg['mode']=provider
    chosen=[a for a in spec['assets'] if not selected or a['id']==selected]
    if not chosen:raise ValueError('Không tìm thấy asset.')
    style=visual_style(p.get('systemPrompt'))
    library=p.setdefault('motionAssets',{})
    for i,a in enumerate(chosen):
        progress(f'ASSET {i+1}/{len(chosen)} · {a["id"]} · {provider}')
        variations=p.setdefault('assetVariations',{})
        if force:
            variations[a['id']]=variations.get(a['id'],0)+1
            # Persist the attempt even if drawing/cutout fails; the next explicit redraw must use a new seed.
            save_project(p)
        variation=variations.get(a['id'],0)
        foreground=a['role']!='background'
        bible=p['story'].get('storyboard',{}).get('visualBible','')
        prompt=a['prompt']+'\n'+('ONE isolated subject, full silhouette, centered, generous margin, plain white background, no scenery, no floor, no shadow, no text.' if foreground else 'Empty establishing background. No foreground main object, no people, no text.')+('\nSHARED VISUAL BIBLE:\n'+bible if bible else '')+'\nART DIRECTION:\n'+style
        ref=p.get('assets',{}).get(p['story']['scenes'][0]['id'],{}).get('image')
        # Local cache identity excludes all API credentials and models.
        identity=cfg if provider=='api' else {'mode':'local','engine':'flux-klein4-q4','steps':4}
        parts=(prompt,identity,p['aspect'],p['quality'],variation,motion.VERSION)
        key=fingerprint(*parts,ref['hash']) if ref else fingerprint(*parts)
        old=library.get(a['id'],{})
        if old.get('hash')==key and media_path(p['id'],old['file']).exists():
            progress('Dùng asset cache · '+a['id']+' · không gọi AI');continue
        name='asset-'+key+'.png';target=work/name;raw=work/('raw-'+key+'.png');quality={}
        if not target.is_file():
            if not raw.is_file():
                pending=work/('raw-'+key+'-part.png')
                if provider=='local':
                    w,h=(640,640) if foreground else media.canvas(p['aspect'],p['quality'])
                    models.local_image(prompt,pending,w,h,seed=42+17*variation,ref=media_path(p['id'],ref['file']) if ref else None)
                else:models.api_image(prompt,pending,cfg,system_prompt=style,aspect='1:1' if foreground else p['aspect'],reference=media_path(p['id'],ref['file']) if ref else None)
                with Image.open(pending) as image:image.verify()
                pending.replace(raw)
            tmp=work/('asset-'+key+'-part.png')
            if foreground:quality=motion.cutout(raw,tmp)
            else:
                with Image.open(raw) as image:image.convert('RGB').save(tmp)
            tmp.replace(target)
        with Image.open(target) as image:w,h=image.size
        library[a['id']]={'file':name,'url':url(p['id'],name),'hash':key,'width':w,'height':h,'role':a['role'],'mode':provider,'cutout':quality}
        invalidate(p);save_project(p)


def handle(action,req,p,work,progress,dispatch):
    if action=='plan_assets':plan(p,work,progress,bool(req.get('force')))
    elif action=='save_motion':
        update(p,motion.validate(req.get('motionSpec'),p['story']));save_project(p)
    elif action=='generate_assets':
        plan(p,work,progress);artwork(p,work,progress,req.get('assetId'),bool(req.get('force')))
    elif action=='motion_preview':return motion.payload(p,req.get('sceneId'))
    elif action=='generate':
        stage=req.get('stage','all');selected=req.get('sceneId')
        if stage not in ('all','image','voice','video'):raise ValueError('Phân đoạn không hợp lệ.')
        story=validate_story(p['story'],p['problem'],require_board=p.get('requiresStoryboard',False))
        scenes=[s for s in story['scenes'] if not selected or s['id']==selected]
        if not scenes:raise ValueError('Không tìm thấy cảnh.')
        if stage=='voice':raise ValueError('Giọng đọc dùng pipeline hiện có.')
        plan(p,work,progress)
        if stage in ('all','image'):artwork(p,work,progress,force=bool(req.get('force')))
        if stage=='image':return p
        if stage=='all':
            dispatch({'action':'generate','projectId':p['id'],'stage':'voice','sceneId':selected},progress)
            p=load_project(p['id'])
        for s in scenes:
            sid=s['id'];a=p['assets'].setdefault(sid,{})
            if not a.get('voice'):raise ValueError('Tạo giọng đọc trước khi dựng cảnh.')
            payload=motion.payload(p,sid)
            key=fingerprint(payload,{k:v['hash'] for k,v in p['motionAssets'].items()},a['voice']['hash'],motion.RENDER_VERSION)
            name='motion-'+key+'.mp4';target=work/name
            progress('Motion Canvas local · '+s['title']+' · không gọi API video')
            if not target.is_file():
                # Reject overlong dialogue BEFORE rendering frames.
                if media.probe(media_path(p['id'],a['voice']['file']))['duration']/max(.1,s['seconds']-.2)>1.28:
                    raise ValueError('Lời thoại dài hơn cảnh. Hãy rút ngắn lời hoặc tăng thời lượng.')
                source=work/('motion-'+key+'.json');silent=work/('silent-'+key+'.mp4');write(source,payload)
                if not silent.is_file():media.run(['node',ROOT/'render/motion.mjs',source,silent],work/'motion-render.log')
                media.motion_voice(silent,media_path(p['id'],a['voice']['file']),target,s['seconds'])
            if a.get('video',{}).get('hash')!=key:p['exports']=[]
            a['video']={'file':name,'url':url(p['id'],name),'hash':key,'mode':'local','engine':'Motion Canvas','duration':media.probe(target)['duration']}
            save_project(p)
        if stage=='all' and not selected:
            return dispatch({'action':'merge','projectId':p['id'],'items':[{'projectId':p['id'],'file':p['assets'][s['id']]['video']['file']} for s in story['scenes']],'aspect':p['aspect'],'transition':''},progress)
    return p
