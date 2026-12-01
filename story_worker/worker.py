"""One managed request per process. Input stdin; status file is the only public output."""
import contextlib
import json
import os
import shutil
import sys
import time
import uuid
from pathlib import Path

from core import (ROOT, STORE, SETTINGS, ICONTENT, settings, public_settings, save_settings, read, write,
                  validate_story, safe_id, text, fingerprint, project_dir, load_project, save_project, media_path, url, visual_style, DEFAULT_VISUAL_PROMPT)


def new_id(): return str(int(time.time()*1000))+'-'+uuid.uuid4().hex[:8]


def public_project(p):
    return {**p, 'notice':'Câu chuyện hư cấu phục vụ giảng dạy. Tranh/chuyển động AI chưa được kiểm chứng định lượng; giáo viên duyệt nội dung trước khi dùng.'}


def dispatch(req, progress):
    import models
    import media
    action=req.get('action')
    if action=='inspect':
        projects=[]
        for f in STORE.glob('*/project.json'):
            try:
                p=read(f); projects.append({'id':p['id'],'title':p.get('story',{}).get('title') if p.get('story') else 'Kịch bản chưa hoàn tất','created':p['created'],
                                           'sceneCount':len(p['story']['scenes']) if p.get('story') else 0,
                                           'clipCount':sum(bool(a.get('video')) for a in p.get('assets',{}).values())})
            except (ValueError,KeyError): pass
        return {'local':models.discover(),'settings':public_settings(),'projects':sorted(projects,key=lambda p:p['created'],reverse=True)[:100],'transitions':media.TRANSITIONS,
                'defaults':{'visualSystemPrompt':DEFAULT_VISUAL_PROMPT}}
    if action=='settings': return save_settings(SETTINGS,req.get('settings',{}))
    if action=='check_models':
        from urllib.parse import urlsplit
        slot=req.get('slot')
        if slot not in ('writer','image','voice','video'):raise ValueError('Slot không hợp lệ.')
        cfg=settings()[slot]
        for k,v in req.get('config',{}).items():
            if k in ('url','model','key','protocol','imageModel','quality','voice','actorAuthorization') and v:
                cfg[k]=text(v,'Cấu hình',4000)
        if req.get('config',{}).get('clearKey') is True:cfg['key']=''
        if req.get('config',{}).get('clearActorAuthorization') is True:cfg['actorAuthorization']=''
        parsed=urlsplit(cfg['url'])
        if parsed.scheme not in ('http','https') or not parsed.hostname or parsed.username or parsed.password or parsed.query or parsed.fragment:
            raise ValueError('URL kiểm tra không hợp lệ; không chứa key/query/credential.')
        return models.check_models(slot,cfg)
    if action=='load': return public_project(load_project(req.get('projectId')))
    if action=='new_montage':
        p={'id':new_id(),'created':time.time(),'problem':'','aspect':'16:9','quality':'final','story':None,'assets':{},'exports':[],'imports':[]}
        save_project(p); return public_project(p)
    if action=='plan':
        problem=text(req.get('problem'),'Đề bài',6000)
        if len(problem)<15: raise ValueError('Đề bài quá ngắn.')
        aspect=req.get('aspect','16:9'); quality=req.get('quality','preview')
        if aspect not in ('16:9','9:16','1:1') or quality not in ('preview','final'): raise ValueError('Khung hình hoặc chất lượng không hợp lệ.')
        reference_mode=req.get('referenceMode','independent')
        if reference_mode not in ('independent','first'): raise ValueError('Chế độ tham chiếu không hợp lệ.')
        style=visual_style(req.get('systemPrompt'))
        renderer=req.get('renderer','motioncanvas');asset_provider=req.get('assetProvider','local')
        if renderer not in ('motioncanvas','storyboard') or asset_provider not in ('local','api'):raise ValueError('Renderer hoặc nguồn asset không hợp lệ.')
        writer_cfg=settings()['writer'];writer_id=models.writer_identity(writer_cfg)
        cache=fingerprint(problem,aspect,quality,reference_mode,style,renderer,asset_provider,writer_id,'story-v5')
        if not req.get('force'):
            candidates=[]
            for f in STORE.glob('*/project.json'):
                p=read(f,{})
                if p.get('planHash')==cache and p.get('story'):candidates.append(p)
            if candidates:return public_project(max(candidates,key=lambda p:p.get('created',0)))
        pid=new_id(); work=project_dir(pid); work.mkdir(parents=True)
        p={'id':pid,'created':time.time(),'problem':problem,'aspect':aspect,'quality':quality,'referenceMode':reference_mode,'systemPrompt':style,'story':None,'assets':{},'exports':[], 'planHash':cache}
        p.update(renderer=renderer,assetProvider=asset_provider,requiresStoryboard=True)
        p['writerFingerprint']=writer_id;p['writer']={k:writer_cfg.get(k) for k in ('mode','model','protocol','effort')}
        save_project(p)
        from core import story_schema
        instruction=Path(__file__).with_name('director-system.txt').read_text(encoding='utf-8')
        story=models.json_model(instruction,problem,story_schema(problem,directed=True),work,progress,system_prompt=style,cfg=writer_cfg)
        try: p['story']=validate_story(story,problem,require_board=True)
        except ValueError as error:
            # Expose only structurally safe drafts for teacher correction; media generation still rejects them.
            p['story']=validate_story(story,problem,draft=True); p['validationError']=str(error)
        save_project(p)
        return public_project(p)
    p=load_project(req.get('projectId')); pid=p['id']; work=project_dir(pid)
    if action=='draw_storyboard':return dispatch({**req,'action':'generate','stage':'image','fullStoryboard':True},progress)
    if action in ('plan_assets','save_motion','generate_assets','motion_preview') or (action=='generate' and p.get('renderer')=='motioncanvas' and req.get('stage','all')!='voice' and not req.get('fullStoryboard')):
        import motion_pipeline
        result=motion_pipeline.handle(action,req,p,work,progress,dispatch)
        return result if action=='motion_preview' else public_project(result)
    if action=='save':
        story=validate_story(req.get('story'),p['problem'],require_board=p.get('requiresStoryboard',False))
        reference_mode=req.get('referenceMode',p.get('referenceMode','first'))
        if reference_mode not in ('first','independent'): raise ValueError('Chế độ tham chiếu không hợp lệ.')
        mode_changed=reference_mode!=p.get('referenceMode','first')
        style=visual_style(req.get('systemPrompt',p.get('systemPrompt')))
        style_changed=style!=p.get('systemPrompt')
        renderer=req.get('renderer',p.get('renderer','storyboard'));asset_provider=req.get('assetProvider',p.get('assetProvider','local'))
        if renderer not in ('motioncanvas','storyboard') or asset_provider not in ('local','api'):raise ValueError('Renderer hoặc nguồn asset không hợp lệ.')
        renderer_changed=renderer!=p.get('renderer','storyboard')
        # A script change keeps unaffected media. Never silently show an old clip as current.
        before={s['id']:s for s in p['story']['scenes']} if p.get('story') else {}
        chars_changed=not p.get('story') or story['characters']!=p['story']['characters']
        old_board=(p.get('story') or {}).get('storyboard',{});new_board=story.get('storyboard',{})
        direction_changed=new_board!=old_board
        bible_changed=new_board.get('visualBible')!=old_board.get('visualBible')
        assets=p.get('assets',{})
        first=story['scenes'][0]
        first_changed=p.get('referenceMode','first')=='first' and (not p.get('story') or first['id']!=p['story']['scenes'][0]['id'] or first['visualPrompt']!=before.get(first['id'],{}).get('visualPrompt'))
        for s in story['scenes']:
            old=before.get(s['id'],{}); a=assets.setdefault(s['id'],{})
            if chars_changed or first_changed or mode_changed or style_changed or s['visualPrompt']!=old.get('visualPrompt'): a.pop('image',None); a.pop('video',None)
            if s['dialogue']!=old.get('dialogue') or s['speaker']!=old.get('speaker'): a.pop('voice',None); a.pop('video',None)
            if s['seconds']!=old.get('seconds'): a.pop('video',None)
            if renderer_changed:a.pop('video',None)
        if direction_changed:
            for s in story['scenes']:
                a=assets.get(s['id'],{});a.pop('video',None)
                old_shot=next((q for q in old_board.get('shots',[]) if q['id']==s['id']),{})
                new_shot=next((q for q in new_board.get('shots',[]) if q['id']==s['id']),{})
                if bible_changed or any(old_shot.get(k)!=new_shot.get(k) for k in ('action','shot')):a.pop('image',None)
        if bible_changed:p.pop('motionAssets',None)
        if chars_changed or {s['id'] for s in story['scenes']}!=set(before) or any(s['visualPrompt']!=before.get(s['id'],{}).get('visualPrompt') for s in story['scenes']):
            p.pop('motionSpec',None);p.pop('motionAssets',None)
            p.pop('motionDraft',None);p.pop('motionPlanError',None)
            if renderer=='motioncanvas':
                for a in assets.values():a.pop('video',None)
        if style_changed or asset_provider!=p.get('assetProvider','local'):
            p.pop('motionAssets',None)
            for a in assets.values():a.pop('video',None)
        p['renderer']=renderer;p['assetProvider']=asset_provider
        p['assets']={s['id']:assets.get(s['id'],{}) for s in story['scenes']}; p['story']=story
        p['referenceMode']=reference_mode; p['systemPrompt']=style; p['planHash']=fingerprint(p['problem'],p['aspect'],p['quality'],reference_mode,style,renderer,asset_provider,p.get('writerFingerprint','legacy'),'story-v5')
        p['exports']=[]; p.pop('validationError',None); save_project(p); return public_project(p)
    if action=='generate':
        story=validate_story(p['story'],p['problem'],require_board=p.get('requiresStoryboard',False)); cfg=settings(); stage=req.get('stage','all')
        if req.get('fullStoryboard'):cfg['image']={**cfg['image'],'mode':p.get('assetProvider','local')}
        if stage not in ('all','image','voice','video'): raise ValueError('Phân đoạn không hợp lệ.')
        selected=req.get('sceneId'); scenes=[s for s in story['scenes'] if not selected or s['id']==selected]
        if not scenes: raise ValueError('Không tìm thấy cảnh.')
        chars={c['id']:c for c in story['characters']}
        phases=('image','voice','video') if stage=='all' else (stage,)
        if 'video' in phases and cfg['video']['mode']=='api': models.validate_video_config(cfg['video'])
        style=visual_style(p.get('systemPrompt')); p['systemPrompt']=style
        for phase in phases:
            for index,s in enumerate(scenes):
                sid=s['id']; a=p['assets'].setdefault(sid,{})
                variations=p.setdefault('variations',{}).setdefault(sid,{})
                if req.get('force'): variations[phase]=variations.get(phase,0)+1
                variation=variations.get(phase,0)
                progress(f'{phase.upper()} · {s["title"]} ({index+1}/{len(scenes)})')
                phase_changed=False
                if phase=='image':
                    shot=next((q for q in story.get('storyboard',{}).get('shots',[]) if q['id']==sid),None)
                    direction='\nDIRECTOR SHOT: '+json.dumps({k:shot[k] for k in ('shot','action')},ensure_ascii=False,separators=(',',':')) if shot else ''
                    visual=s['visualPrompt']+direction+('\nShared visual bible: '+story['storyboard']['visualBible'] if story.get('storyboard') else '')+'\nCharacter consistency: '+ '; '.join(c['description'] for c in story['characters'])+'\nNo text, letters, numbers, watermarks. Educational storytelling illustration, not a verified scientific simulation.\nVISUAL SYSTEM PROMPT (takes priority over conflicting art-style words in the scene):\n'+style
                    first=p['assets'].get(story['scenes'][0]['id'],{}).get('image') if sid!=story['scenes'][0]['id'] and (req.get('fullStoryboard') or p.get('referenceMode','first')=='first') else None
                    if req.get('fullStoryboard') and sid!=story['scenes'][0]['id'] and not first:raise ValueError('Vẽ khung storyboard đầu tiên trước để làm ảnh tham chiếu; không tự gọi thêm model.')
                    key=fingerprint(visual,cfg['image'],p['aspect'],p['quality'],first and first['hash'],variation,'flux4steps-cpu-te-v2')
                    phase_changed=key!=a.get('image',{}).get('hash')
                    name='image-'+key+'.png'; target=work/name
                    if not target.is_file():
                        pending=work/('image-'+key+'-part.png')
                        if cfg['image']['mode']=='local':
                            w,h=media.canvas(p['aspect'],p['quality'])
                            models.local_image(visual,pending,w,h,seed=42+variation*17,ref=media_path(pid,first['file']) if first else None)
                        else: models.api_image(visual,pending,cfg['image'],system_prompt=style,aspect=p['aspect'],reference=media_path(pid,first['file']) if first else None)
                        from PIL import Image
                        with Image.open(pending) as image: image.verify()
                        pending.replace(target)
                    if (p.get('referenceMode','first')=='first' or req.get('fullStoryboard')) and sid==story['scenes'][0]['id'] and key!=a.get('image',{}).get('hash'):
                        for other_id,other in p['assets'].items():
                            if other_id!=sid: other.pop('image',None); other.pop('video',None)
                        if req.get('fullStoryboard') and p.get('renderer')=='motioncanvas':p.pop('motionAssets',None)
                    a['image']={'file':name,'url':url(pid,name),'hash':key,'mode':cfg['image']['mode']}
                    if phase_changed: a.pop('video',None)
                elif phase=='voice':
                    key=fingerprint(s['dialogue'],cfg['voice'],variation,'vieneu-v1'); name='voice-'+key+'.wav'; target=work/name
                    phase_changed=key!=a.get('voice',{}).get('hash')
                    if not target.is_file():
                        pending=work/('voice-'+key+'-part.wav')
                        if cfg['voice']['mode']=='local': models.local_voice(s['dialogue'],pending,cfg['voice']['voice'])
                        else: models.api_voice(s['dialogue'],pending,cfg['voice'])
                        if not media.probe(pending)['duration']: raise ValueError('Giọng đọc không có thời lượng hợp lệ.')
                        pending.replace(target)
                    if not media.probe(target)['duration']: raise ValueError('Giọng đọc không có thời lượng hợp lệ.')
                    a['voice']={'file':name,'url':url(pid,name),'hash':key,'mode':cfg['voice']['mode']}
                    if phase_changed: a.pop('video',None)
                else:
                    if not a.get('image') or not a.get('voice'): raise ValueError('Cần tạo ảnh và lời thoại trước khi dựng video cảnh này.')
                    key=fingerprint(a['image']['hash'],a['voice']['hash'],s['dialogue'],chars[s['speaker']]['name'],s['seconds'],cfg['video'],p['aspect'],p['quality'],variation,'render-v1')
                    phase_changed=key!=a.get('video',{}).get('hash')
                    name='clip-'+key+'.mp4'; target=work/name
                    if not target.is_file():
                        overlay=work/('caption-'+key+'.png'); w,h=media.canvas(p['aspect'],p['quality'])
                        media.caption(overlay,chars[s['speaker']]['name'],s['dialogue'],w,h)
                        native=None
                        if cfg['video']['mode']=='api':
                            native=work/('native-'+key+'.mp4')
                            if not native.is_file():
                                pending=work/('native-'+key+'-download.mp4')
                                models.api_video(s['visualPrompt']+' Subtle natural motion. No speech, no text. Preserve the character design and this art direction:\n'+style,media_path(pid,a['image']['file']),pending,cfg['video'],p['aspect'],progress)
                                native_info=media.probe(pending)
                                if not native_info['width'] or not native_info['duration']: raise ValueError('API không trả video có hình và thời lượng hợp lệ.')
                                pending.replace(native)
                        media.scene_clip(media_path(pid,a['image']['file']),media_path(pid,a['voice']['file']),overlay,target,s['seconds'],p['aspect'],p['quality'],native)
                    info=media.probe(target)
                    a['video']={'file':name,'url':url(pid,name),'hash':key,'mode':cfg['video']['mode'],'duration':info['duration']}
                if phase_changed: p['exports']=[]
                save_project(p)
        if stage=='all' and not selected:
            return dispatch({'action':'merge','projectId':pid,'items':[{'projectId':pid,'file':p['assets'][s['id']]['video']['file']} for s in story['scenes']],
                             'aspect':p['aspect'],'transition':''},progress)
        return public_project(p)
    if action=='merge':
        requested=req.get('items',[])
        if not isinstance(requested,list) or not requested: raise ValueError('Chọn ít nhất một video để ghép.')
        items=[]
        for item in requested:
            source=media_path(item.get('projectId',pid),item.get('file',''))
            if source.suffix.lower() not in ('.mp4','.webm','.mkv'): raise ValueError('Bàn ghép hiện nhận video MP4/WebM/MKV.')
            if not source.is_file(): raise ValueError('Clip đã chọn không còn tồn tại.')
            items.append({'path':source,'edit':item.get('edit',{})})
        key=fingerprint(requested,req.get('aspect',p['aspect']),req.get('transition',''),req.get('transDuration',.5),'merge-v1')
        name='film-'+key+'.mp4'; out=work/name
        progress('FFmpeg đang ghép video và chuẩn hóa âm thanh…')
        info=media.probe(out) if out.is_file() else media.montage(items,out,req.get('aspect',p['aspect']),req.get('transition',''),req.get('transDuration',.5))
        export={'file':name,'url':url(pid,name),'duration':info['duration'],'created':time.time(),'items':requested}
        p['exports']=[export]+[e for e in p.get('exports',[]) if e['file']!=name][:19]; save_project(p)
        return public_project(p)
    if action=='import':
        name=req.get('file',''); source=media_path('uploads',name)
        if not source.exists(): raise ValueError('Không tìm thấy tệp upload.')
        info=media.probe(source)
        if not info['width'] or not .2<=info['duration']<=1800: raise ValueError('Video upload cần dài 0,2 giây đến 30 phút.')
        entry={'file':name,'projectId':'uploads','url':url('uploads',name),**info}
        p.setdefault('imports',[]).append(entry); save_project(p); return public_project(p)
    raise ValueError('Tác vụ Phase 2 không hỗ trợ.')


def main():
    # stdout/stderr may contain third-party loading messages: never expose them over HTTP.
    state=Path(sys.argv[1]); req=json.loads(sys.stdin.read()); started=time.time()
    def progress(message): write(state,{'status':'running','message':message,'started':started})
    try:
        progress('Đang chuẩn bị tác vụ Phase 2…')
        with contextlib.redirect_stdout(sys.stderr): result=dispatch(req,progress)
        write(state,{'status':'done','result':result,'message':'Hoàn tất','elapsed':round(time.time()-started,2)})
    except Exception as e:
        # Only our own validation errors are public; remote/library exceptions may contain auth URLs.
        message=str(e) if type(e) is ValueError else 'Không chạy được phân đoạn. Xem log local của tác vụ; không tự gọi lại model.'
        import traceback
        with open(state.with_suffix('.log'),'a',encoding='utf-8') as log:
            print(type(e).__name__,file=log)
            traceback.print_tb(e.__traceback__,file=log)
        write(state,{'status':'error','message':message,'elapsed':round(time.time()-started,2)})


if __name__=='__main__': main()
