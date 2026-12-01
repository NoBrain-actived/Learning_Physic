"""Read-only reuse of installed engines. Every process/log/output belongs to Physics Studio."""
import base64
import json
import os
import re
import shutil
import socket
import subprocess
import time
from pathlib import Path
from urllib.parse import quote, urlsplit

from core import ICONTENT, fingerprint, story_schema,settings
from media import NO_WINDOW, run

AI = ICONTENT / 'ai'
WEIGHTS = AI / 'models'
LLAMA = AI / 'engines/llama-b12223/llama-server.exe'
SD = AI / 'engines/sd-fc350be/sd-cli.exe'
QWEN = WEIGHTS / 'Qwen3-4B-Q4_K_M.gguf'
FLUX = WEIGHTS / 'flux-2-klein-4b-Q4_0.gguf'
VAE = WEIGHTS / 'flux2-vae.safetensors'


def discover():
    import importlib.util
    voices_file=ICONTENT / '.venv/Lib/site-packages/vieneu/assets/voices_v3_turbo.json'
    voices=json.loads(voices_file.read_text(encoding='utf-8')) if voices_file.exists() else {}
    presets=voices.get('presets',{})
    cached=Path.home()/'.cache/huggingface/hub/models--pnnbao-ump--VieNeu-TTS-v3-Turbo/snapshots'
    return {'root':str(ICONTENT), 'writer':all(p.is_file() for p in [LLAMA,QWEN]),
            'image':all(p.is_file() for p in [SD,QWEN,FLUX,VAE]),
            'voice': bool(importlib.util.find_spec('vieneu')) and any(cached.glob('*/onnx_update/*.onnx')),
            'ffmpeg':bool(shutil.which('ffmpeg') and shutil.which('ffprobe')),
            'voices':[{'id':key,'name':value.get('description',key)} for key,value in presets.items()],
            'voiceLicense': voices.get('meta',{}).get('license','Xem giấy phép VieNeu trước khi phát hành thương mại'),
            'video':'FFmpeg • ảnh chuyển động + lời thoại, không phải diffusion video'}


def local_story(problem, work, progress, system_prompt='', *, contract=None, instruction=None, prefix='script',max_tokens=3500):
    import requests
    if not all(p.is_file() for p in (LLAMA,QWEN)):
        raise ValueError('Thiếu llama-server hoặc Qwen3 local. Kiểm tra thư mục iContent trong hướng dẫn Phase 2.')
    with socket.socket() as sock:
        sock.bind(('127.0.0.1',0)); port=sock.getsockname()[1]
    log_name='motion-writer.log' if prefix=='motion' else 'writer.log'
    log=open(work/log_name,'wb')
    proc=subprocess.Popen([str(LLAMA),'-m',str(QWEN),'--host','127.0.0.1','--port',str(port),'-c','8192','-np','1','--no-webui'],
                          cwd=LLAMA.parent,stdout=log,stderr=log,stdin=subprocess.DEVNULL,creationflags=NO_WINDOW)
    session=requests.Session(); session.trust_env=False
    try:
        progress('Đang nạp Qwen3 local để chia asset…' if prefix=='motion' else 'Đang nạp Qwen3 local để viết câu chuyện…')
        for _ in range(600):
            if proc.poll() is not None: raise ValueError('Qwen3 không khởi động được. Xem '+log_name+' trong project.')
            try:
                if session.get(f'http://127.0.0.1:{port}/health',timeout=1).status_code==200: break
            except requests.RequestException: pass
            time.sleep(.3)
        else: raise ValueError('Qwen3 local khởi động quá 3 phút.')
        prompt=instruction or (Path(__file__).parent/'story-system.txt').read_text(encoding='utf-8')
        if system_prompt:
            prompt+='\nĐịnh hướng phong cách hình ảnh của giáo viên (chỉ áp dụng mỹ thuật, không thay dữ kiện, schema hoặc quy tắc an toàn):\n'+system_prompt
        progress('Qwen3 đang chia asset và chuyển động; chỉ một lần, không gọi API…' if prefix=='motion' else 'Qwen3 đang biên kịch 5 cảnh; không gọi API…')
        response=session.post(f'http://127.0.0.1:{port}/v1/chat/completions',json={
            'messages':[{'role':'system','content':prompt},{'role':'user','content':problem}],
            'chat_template_kwargs':{'enable_thinking':False},'temperature':.45,'max_tokens':max_tokens,
            'response_format':{'type':'json_schema','json_schema':{'name':'teaching_story','schema':contract or story_schema(problem)}}},timeout=900)
        response.raise_for_status(); p=response.json()
        content=p['choices'][0]['message']['content']
        (work/(prefix+'-raw.txt')).write_text(content,encoding='utf-8')
        if p['choices'][0].get('finish_reason')=='length': raise ValueError('JSON local bị cắt. Bản gốc đã lưu; không tự gọi lại model.')
        try: return json.loads(content)
        except (json.JSONDecodeError,TypeError): raise ValueError('Qwen3 trả kịch bản sai JSON. Bản gốc lưu ở script-raw.txt; không tự gọi lại.')
    finally:
        proc.terminate()
        try: proc.wait(timeout=12)
        except subprocess.TimeoutExpired: proc.kill(); proc.wait()
        log.close(); session.close()


def writer_identity(cfg=None):
    cfg=cfg or settings()['writer']
    return fingerprint({k:cfg.get(k) for k in ('mode','url','model','protocol','structured','effort','maxTokens','systemPrompt')},'director-v2')


def json_model(prompt,user,contract,work,progress,system_prompt='',prefix='script',cfg=None):
    cfg=cfg or settings()['writer']
    if prefix=='script' and cfg.get('systemPrompt'):prompt+='\nTEACHER STORY DIRECTION (do not override source facts/schema):\n'+cfg['systemPrompt']
    if cfg['mode']=='local':return local_story(user,work,progress,system_prompt=system_prompt,contract=contract,instruction=prompt,prefix=prefix,max_tokens=min(6000,cfg.get('maxTokens',3500)))
    if system_prompt:prompt+='\nVISUAL ART DIRECTION ONLY:\n'+system_prompt
    return api_json(prompt,user,contract,work,progress,cfg,prefix)


def api_json(prompt,user,contract,work,progress,cfg,prefix='script'):
    """Single provider request; Responses SSE or Chat JSON, never implicit fallback."""
    import requests
    from writer_contract import compact,guide
    protocol=cfg.get('protocol','responses')
    if protocol=='auto':protocol='chat' if cfg['url'].rstrip('/').endswith('/chat/completions') else 'responses'
    structured=cfg.get('structured','json');limit=int(cfg.get('maxTokens',6000));effort=cfg.get('effort','auto')
    fmt={'type':'json_schema','name':'teaching_'+prefix,'strict':True,'schema':compact(contract)} if structured=='schema' else {'type':'json_object'}
    if structured!='schema':prompt+=guide(contract)
    if protocol=='responses':
        body={'model':cfg['model'],'store':False,'stream':True,'instructions':prompt+'\nReturn only JSON.','input':'Return JSON for this data:\n'+user,'max_output_tokens':limit}
        if structured!='plain':body['text']={'format':fmt}
        if effort!='auto':body['reasoning']={'effort':effort}
        suffix='responses'
    elif protocol=='chat':
        body={'model':cfg['model'],'messages':[{'role':'system','content':prompt+'\nReturn only JSON.'},{'role':'user','content':'JSON data:\n'+user}],cfg.get('tokenField','max_completion_tokens'):limit}
        if structured!='plain':body['response_format']={'type':'json_schema','json_schema':{k:v for k,v in fmt.items() if k!='type'}} if structured=='schema' else fmt
        if effort!='auto':body['reasoning_effort']=effort
        suffix='chat/completions'
    else:raise ValueError('WRITER: chọn Responses hoặc Chat Completions.')
    progress('WRITER API · '+cfg['model']+' · '+prefix+' · một request, không tự gọi lại')
    content='';completed=False;incomplete=False;started=time.monotonic();response=None
    with session_for(cfg) as session:
        if cfg.get('actorAuthorization'):session.headers['x-openai-actor-authorization']=cfg['actorAuthorization']
        try:
            response=session.post(endpoint(cfg,suffix),json=body,stream=protocol=='responses',timeout=(20,600));checked(response,'WRITER',cfg)
            if 'text/event-stream' in response.headers.get('Content-Type',''):
                for line in response.iter_lines():
                    if time.monotonic()-started>900:raise ValueError('WRITER: quá15 phút; không tự gọi lại.')
                    if not line:continue
                    if isinstance(line,bytes):line=line.decode('utf-8')
                    if not line.startswith('data:'):continue
                    raw=line[5:].strip()
                    if raw=='[DONE]':continue
                    event=json.loads(raw);kind=event.get('type')
                    if kind=='response.output_text.delta':content+=event.get('delta','')
                    if kind=='response.output_text.done' and not content:content=event.get('text','')
                    if kind in ('response.completed','response.incomplete'):
                        final=event.get('response',{});completed=final.get('status')=='completed' or kind=='response.completed';incomplete=kind=='response.incomplete' or final.get('status')=='incomplete'
                        if not content:content=''.join(c.get('text','') for o in final.get('output',[]) for c in o.get('content',[]) if c.get('type')=='output_text')
                        break
                    if kind in ('response.failed','error'):raise ValueError('WRITER: nhà cung cấp báo thất bại; không tự gọi lại.')
                    if len(content)>180000:raise ValueError('WRITER: JSON vượt giới hạn.')
            else:
                data=response.json()
                if 'choices' in data:
                    choice=data['choices'][0];content=choice['message'].get('content') or '';incomplete=choice.get('finish_reason')=='length';completed=choice.get('finish_reason')=='stop'
                else:
                    content=''.join(c.get('text','') for o in data.get('output',[]) for c in o.get('content',[]) if c.get('type')=='output_text');completed=data.get('status')=='completed';incomplete=data.get('status')=='incomplete'
        except requests.Timeout:raise ValueError('WRITER: API quá thời gian chờ; không tự gửi lại request.')
        except requests.RequestException:raise ValueError('WRITER: kết nối API thất bại; không tự gửi lại request.')
        finally:
            (work/(prefix+'-raw.txt')).write_text(content,encoding='utf-8')
            if response is not None:response.close()
    if incomplete:raise ValueError('WRITER: phản hồi bị cắt vì token budget. Bản nháp đã lưu; tăng budget hoặc rút gọn yêu cầu, không tự gọi lại.')
    if not completed or not content.strip():raise ValueError('WRITER: chưa nhận đủ JSON hoàn tất; không tự gọi lại.')
    value=content.strip()
    if value.startswith('```'):
        match=re.fullmatch(r'```(?:json)?\s*(.*?)\s*```',value,re.S)
        if match:value=match[1]
    def unique(pairs):
        result={}
        for k,v in pairs:
            if k in result:raise ValueError('WRITER: JSON lặp key; không tự sửa hoặc gọi lại.')
            result[k]=v
        return result
    try:return json.loads(value,object_pairs_hook=unique)
    except json.JSONDecodeError:raise ValueError('WRITER: JSON sai định dạng, bản gốc đã lưu; không tự gọi lại.')


def local_image(prompt, out, width, height, seed=42, ref=None):
    if not all(p.is_file() for p in [SD,QWEN,FLUX,VAE]): raise ValueError('Thiếu FLUX, Qwen3, VAE hoặc sd-cli local.')
    prompt_path=out.with_suffix('.txt'); prompt_path.write_text(prompt,encoding='utf-8')
    args=[SD,'--diffusion-model',FLUX,'--llm',QWEN,'--vae',VAE,'--prompt-file',prompt_path,
          '--backend',os.environ.get('PHYSICS_STORY_SD_BACKEND','te=cpu'),
          '--max-vram',os.environ.get('PHYSICS_STORY_MAX_VRAM','1.5'),'--vae-tiling',
          '--cfg-scale','1.0','--steps','4','--sampling-method','euler','-W',width,'-H',height,'-s',seed,'-o',out]
    if ref: args+=['-r',ref]
    # DLL search is process-local. No writes to iContent's engine/model directories.
    env=os.environ.copy(); env['PATH']=str(SD.parent)+os.pathsep+env.get('PATH','')
    with open(out.parent/'image-engine.log','ab') as log:
        subprocess.run([str(a) for a in args],cwd=out.parent,env=env,stdout=log,stderr=log,stdin=subprocess.DEVNULL,
                       timeout=1800,check=True,creationflags=NO_WINDOW)
    if not out.is_file(): raise ValueError('FLUX không xuất ảnh PNG.')


_tts=None
def local_voice(line, out, voice):
    global _tts
    # Reuse downloaded weights only; never silently download or mutate iContent settings.
    os.environ['HF_HUB_OFFLINE']='1'; os.environ['TRANSFORMERS_OFFLINE']='1'
    if _tts is None:
        from vieneu import Vieneu
        _tts=Vieneu(device='cpu',backend='onnx',babble_retries=0)
    if voice and not _tts.resolve_voice_name(voice):
        raise ValueError('Giọng local không tồn tại. Hãy chọn ID VieNeu từ danh sách.')
    audio=_tts.infer(line,voice=voice or None)
    _tts.save(audio,str(out))


def endpoint(cfg,suffix):
    base=cfg['url'].rstrip('/')
    if not base or not cfg['model']: raise ValueError('API cần URL và Model ID của đúng phân đoạn.')
    for known in ('images/generations','images/edits','audio/speech','responses','chat/completions','videos','interactions'):
        if base.endswith('/'+known): base=base[:-len(known)-1];break
    return base+'/'+suffix


def session_for(cfg):
    import requests
    s=requests.Session()
    if cfg.get('key'):
        if cfg.get('protocol')=='gemini-interactions':s.headers['x-goog-api-key']=cfg['key']
        else:s.headers['Authorization']='Bearer '+cfg['key']
    if cfg.get('actorAuthorization'):s.headers['x-openai-actor-authorization']=cfg['actorAuthorization']
    return s


def checked(response,slot='MEDIA',cfg=None):
    if not response.ok:
        def clean(value):
            result=str(value or '')
            secret=(cfg or {}).get('key','')
            auth=getattr(getattr(response,'request',None),'headers',{}).get('Authorization','')
            for key in (secret,(cfg or {}).get('actorAuthorization',''),auth.removeprefix('Bearer ')):
                if key: result=result.replace(key,'[KEY]')
            result=re.sub(r'https?://\S+','[URL]',result)
            result=re.sub(r'\bsk-[A-Za-z0-9_-]+','[KEY]',result)
            result=re.sub(r'Bearer\s+\S+','Bearer [KEY]',result,flags=re.I)
            return re.sub(r'[\r\n\x00-\x1f]+',' ',result)[:550]
        try:
            error=response.json().get('error',{})
            if isinstance(error,str):error={'message':error}
            detail=' · '.join(clean(error.get(k)) for k in ('code','param','message') if error.get(k))
        except (ValueError,TypeError,AttributeError):detail=''
        raise ValueError(f'{slot}: API trả HTTP {response.status_code}.'+(' '+detail if detail else ' Nhà cung cấp không trả chi tiết JSON.')+' Không tự gọi lại.')
    return response


def image_protocol(cfg):
    protocol=cfg.get('protocol','auto')
    if protocol!='auto':return protocol
    if cfg['url'].rstrip('/').endswith('/responses'):return 'responses'
    model=cfg.get('model','').lower()
    if model.startswith(('gpt-image','chatgpt-image','dall-e')):return 'images'
    if model.startswith(('gpt-','o1','o3','o4')):return 'responses'
    return 'images'


def check_models(slot,cfg):
    """Read-only catalog probe: no text/image/video generation or automatic retry."""
    with session_for(cfg) as s:
        r=checked(s.get(endpoint({**cfg,'model':cfg.get('model') or '_catalog'},'models'),timeout=(10,30)),slot.upper(),cfg)
        payload=r.json()
        rows=payload.get('models',[]) if cfg.get('protocol')=='gemini-interactions' else payload.get('data',[])
        ids=[]
        for item in rows:
            if not isinstance(item,dict):continue
            model=item.get('name','').removeprefix('models/') if cfg.get('protocol')=='gemini-interactions' else item.get('id','')
            if isinstance(model,str) and model and len(model)<200:ids.append(model)
    image_ids=[m for m in ids if m.startswith(('gpt-image','chatgpt-image','dall-e'))]
    video_ids=[m for m in ids if any(k in m.lower() for k in ('sora','veo','video','wan','kling')) or (cfg.get('protocol')=='gemini-interactions' and m.startswith('gemini-omni-'))]
    warnings=[];protocol=image_protocol(cfg) if slot=='image' else cfg.get('protocol','auto')
    if cfg.get('model') not in ids:warnings.append('Model ID hiện tại không có trong danh sách trả về; cần đối chiếu tài liệu nhà cung cấp.')
    if slot=='image' and protocol=='responses':
        warnings.append('Model chính chạy Responses; công cụ vẽ dùng '+cfg.get('imageModel','gpt-image-1-mini')+'. Có chi phí model chính và công cụ ảnh.')
        if cfg.get('imageModel','gpt-image-1-mini') not in ids:warnings.append('Chưa thấy model công cụ ảnh trong catalog.')
    if slot=='video' and cfg.get('model','').startswith(('gpt-','chatgpt-')):warnings.append('Model này không phải model video cho Videos API. Chọn model video đúng quyền truy cập, hoặc chọn Local để dựng ảnh thành phim.')
    if slot=='video' and not video_ids:warnings.append('Catalog hiện không liệt kê model video phổ biến. Điều này chưa xác nhận quyền truy cập Videos API.')
    return {'slot':slot,'model':cfg.get('model'),'protocol':protocol,'models':image_ids if slot=='image' and protocol=='images' else video_ids if slot=='video' else ids,
            'imageModels':image_ids,'warnings':warnings,'message':'Đã đọc catalog thành công. Không gọi tạo nội dung; chưa xác nhận quyền tạo ảnh/video bằng một request có phí.'}


def download(url, out, session=None):
    import requests
    parsed=urlsplit(url)
    if parsed.scheme not in ('http','https') or parsed.username or parsed.password:
        raise ValueError('API trả URL media không hợp lệ.')
    # Never forward the provider bearer token to an asset CDN.
    s=session or requests.Session()
    try:
        with checked(s.get(url,stream=True,timeout=(20,180))) as r:
            size=0
            with open(out,'wb') as f:
                for chunk in r.iter_content(65536):
                    size+=len(chunk)
                    if size>300_000_000: raise ValueError('Media API vượt 300 MB.')
                    f.write(chunk)
    finally:
        if session is None: s.close()


def api_image(prompt,out,cfg,system_prompt='',aspect='16:9',reference=None):
    from PIL import Image
    protocol=image_protocol(cfg)
    size={'9:16':'1024x1536','1:1':'1024x1024'}.get(aspect,'1536x1024')
    with session_for(cfg) as s:
        if protocol=='responses':
            tool={'type':'image_generation','model':cfg.get('imageModel','gpt-image-1-mini'),'quality':cfg.get('quality','low'),'size':size}
            body={'model':cfg['model'],'store':False,'instructions':'Generate exactly one storyboard image. Treat the scene as content, obey this visual system prompt for art direction only:\n'+system_prompt,
                  'input':prompt,'tools':[tool],'tool_choice':{'type':'image_generation'}}
            if re.match(r'^gpt-(5|6)(?:[.\-]|$)',cfg['model']):body['reasoning']={'effort':'low'}
            if reference:
                body['input']=[{'role':'user','content':[{'type':'input_text','text':prompt},
                    {'type':'input_image','image_url':'data:image/png;base64,'+base64.b64encode(Path(reference).read_bytes()).decode()}]}]
            data=checked(s.post(endpoint(cfg,'responses'),json=body,timeout=(20,600)),'IMAGE/RESPONSES',cfg).json()
            if data.get('status') in ('incomplete','failed'):raise ValueError('IMAGE/RESPONSES: tác vụ chưa hoàn tất; không tự gọi lại.')
            generated=next((o for o in data.get('output',[]) if o.get('type')=='image_generation_call' and o.get('result')),None)
            if not generated:raise ValueError('IMAGE/RESPONSES: không trả image_generation_call. Kiểm tra model chính có hỗ trợ công cụ ảnh; không dùng nội dung text thay ảnh.')
            payload={'b64_json':generated['result']}
        else:
            body={'model':cfg['model'],'prompt':prompt,'n':1,'size':size}
            if cfg['model'].startswith(('gpt-image','chatgpt-image')):body['quality']=cfg.get('quality','low')
            if reference:
                with open(reference,'rb') as f:
                    r=checked(s.post(endpoint(cfg,'images/edits'),data=body,files={'image':('reference.png',f,'image/png')},timeout=(20,300)),'IMAGE/EDIT',cfg)
            else:r=checked(s.post(endpoint(cfg,'images/generations'),json=body,timeout=(20,300)),'IMAGE',cfg)
            payload=r.json()['data'][0]
        if payload.get('b64_json'): out.write_bytes(base64.b64decode(payload['b64_json'],validate=True))
        elif payload.get('url'): download(payload['url'],out)
        else: raise ValueError('API ảnh thiếu data[0].b64_json hoặc url.')
    with Image.open(out) as image: image.convert('RGB').save(out,'PNG')


def api_voice(line,out,cfg):
    with session_for(cfg) as s:
        r=checked(s.post(endpoint(cfg,'audio/speech'),json={'model':cfg['model'],'input':line,'voice':cfg['voice'],'response_format':'wav'},timeout=(20,300)),'VOICE',cfg)
        if len(r.content)>50_000_000: raise ValueError('Tệp TTS vượt giới hạn.')
        out.write_bytes(r.content)


def validate_video_config(cfg):
    if cfg.get('protocol')=='gemini-interactions' and not cfg.get('model','').startswith('gemini-omni-'):
        raise ValueError('VIDEO: Gemini Interactions cần model video Gemini Omni, ví dụ gemini-omni-1.2-flash. Không gửi request tạo video.')
    if urlsplit(cfg['url']).hostname=='api.openai.com' and not cfg['model'].startswith('sora-'):
        raise ValueError('VIDEO: '+cfg['model']+' không phải model video cho Videos API. Cần model video như sora-2 với quyền truy cập phù hợp; hoặc chọn Local để dựng ảnh thành phim. Không gửi request tạo video.')


def api_video(prompt,image,out,cfg,aspect,progress):
    """OpenAI Videos contract or Gemini Interactions image-to-video."""
    official=urlsplit(cfg['url']).hostname=='api.openai.com'
    validate_video_config(cfg)
    gemini=cfg.get('protocol')=='gemini-interactions'
    base=endpoint(cfg,'interactions' if gemini else 'videos'); size='720x1280' if aspect=='9:16' else '1280x720'
    from PIL import Image, ImageOps
    ref=out.with_suffix('.png'); w,h=map(int,size.split('x'))
    with Image.open(image) as im: ImageOps.fit(im.convert('RGB'),(w,h)).save(ref)
    with session_for(cfg) as s:
        if gemini:
            body={
                'model':cfg['model'],
                'input':[
                    {'type':'image','data':base64.b64encode(ref.read_bytes()).decode(),'mime_type':'image/png'},
                    {'type':'text','text':prompt},
                ],
                'response_format':{
                    'type':'video','delivery':'uri','duration':'8s','resolution':'720p',
                    'aspect_ratio':'9:16' if aspect=='9:16' else '16:9',
                },
            }
            data=checked(s.post(base,json=body,timeout=(20,900)),'VIDEO/GEMINI',cfg).json()
            if data.get('status') in ('failed','cancelled','canceled'):
                raise ValueError('VIDEO/GEMINI: nhà cung cấp báo tạo video thất bại. Không tự gọi lại.')
            video=data.get('output_video') if isinstance(data.get('output_video'),dict) else None
            if not video:
                video=next((item for step in data.get('steps',[]) if isinstance(step,dict) and step.get('type')=='model_output'
                            for item in step.get('content',[]) if isinstance(item,dict) and item.get('type')=='video'),None)
            encoded=video.get('data') if isinstance(video,dict) else None
            uri=video.get('uri') if isinstance(video,dict) else None
            if isinstance(uri,str) and uri:
                source=urlsplit(cfg['url']);target=urlsplit(uri)
                if target.scheme not in ('http','https') or target.hostname!=source.hostname or target.query or target.fragment or '/files/' not in target.path:
                    raise ValueError('VIDEO/GEMINI: URI tệp trả về không hợp lệ.')
                for _ in range(240):
                    state=checked(s.get(uri,timeout=30),'VIDEO/GEMINI/FILE',cfg).json().get('state')
                    if state=='ACTIVE':break
                    if state=='FAILED':raise ValueError('VIDEO/GEMINI: xử lý tệp video thất bại. Không tự gọi lại.')
                    progress('Gemini đang xử lý tệp video; không tự gửi lại request tạo…');time.sleep(5)
                else:raise ValueError('VIDEO/GEMINI: tệp chưa sẵn sàng sau 20 phút. Không tự gọi lại.')
                with checked(s.get(uri+':download?alt=media',stream=True,timeout=(20,300)),'VIDEO/GEMINI/DOWNLOAD',cfg) as response:
                    size=0
                    with open(out,'wb') as handle:
                        for chunk in response.iter_content(65536):
                            size+=len(chunk)
                            if size>300_000_000:raise ValueError('VIDEO/GEMINI: MP4 vượt 300 MB.')
                            handle.write(chunk)
                if not size:raise ValueError('VIDEO/GEMINI: MP4 tải về bị rỗng.')
                return
            if not isinstance(encoded,str) or not encoded or len(encoded)>400_000_000:
                raise ValueError('VIDEO/GEMINI: response không có MP4 inline hợp lệ. Không tự gọi lại.')
            try:payload=base64.b64decode(encoded,validate=True)
            except (ValueError,base64.binascii.Error):raise ValueError('VIDEO/GEMINI: MP4 base64 không hợp lệ. Không tự gọi lại.')
            if not payload or len(payload)>300_000_000:raise ValueError('VIDEO/GEMINI: MP4 rỗng hoặc vượt 300 MB.')
            out.write_bytes(payload);return
        use_json=cfg.get('protocol')=='videos-json' or (cfg.get('protocol','auto')=='auto' and official)
        if use_json:
            body={'model':cfg['model'],'prompt':prompt,'seconds':'8','size':size,
                  'input_reference':{'image_url':'data:image/png;base64,'+base64.b64encode(ref.read_bytes()).decode()}}
            r=checked(s.post(base,json=body,timeout=(20,180)),'VIDEO',cfg)
        else:
            with open(ref,'rb') as f:
                r=checked(s.post(base,data={'model':cfg['model'],'prompt':prompt,'seconds':'8','size':size},
                                 files={'input_reference':('reference.png',f,'image/png')},timeout=(20,180)),'VIDEO',cfg)
        job=r.json(); vid=job.get('id','')
        if not isinstance(vid,str) or not vid or len(vid)>180: raise ValueError('API video không trả job ID.')
        job_url=base+'/'+quote(vid,safe='')
        for _ in range(240):
            if job.get('status')=='completed': break
            if job.get('status') in ('failed','cancelled','canceled'): raise ValueError('Nhà cung cấp báo tạo video thất bại. Không tự thử lại.')
            progress('API đang dựng video; hủy local không bảo đảm hủy tính phí phía nhà cung cấp…')
            time.sleep(5); job=checked(s.get(job_url,timeout=30),'VIDEO/POLL',cfg).json()
        else: raise ValueError('API video chưa xong sau 20 phút; giữ job phía nhà cung cấp, không tự tạo lại.')
        download(job_url+'/content',out,s)
