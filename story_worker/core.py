"""Phase 2 contracts. No iContent imports, model-generated code, or secrets in outputs."""
import hashlib
import json
import math
import os
import re
import time
from pathlib import Path
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parent.parent
STORE = ROOT / 'story-projects'
SETTINGS = ROOT / '.phase2-settings.json'
ICONTENT = Path(os.environ.get('PHYSICS_ICONTENT_ROOT', r'D:\Youtube\Tools\iContent-0.6.1\iContent'))
SLOTS = ('writer', 'image', 'voice', 'video')
DEFAULT_VISUAL_PROMPT=(Path(__file__).parent/'visual-style.txt').read_text(encoding='utf-8').strip()


def visual_style(value=None):
    if value is None or value=='': return DEFAULT_VISUAL_PROMPT
    return text(value,'System prompt hình ảnh',6000)


def safe_id(value):
    if not isinstance(value, str) or not re.fullmatch(r'[a-zA-Z0-9_-]{1,80}', value):
        raise ValueError('ID không hợp lệ.')
    return value


def read(path, default=None):
    return json.loads(path.read_text(encoding='utf-8')) if path.exists() else default


def write(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix('.tmp')
    tmp.write_text(json.dumps(value, ensure_ascii=False, indent=2), encoding='utf-8')
    # Windows readers (Axum polling / antivirus) can briefly deny FILE_SHARE_DELETE.
    # Retry only this local atomic rename, never inference or an API request.
    for attempt in range(10):
        try:
            os.replace(tmp, path)
            return
        except PermissionError:
            if attempt==9: raise
            time.sleep(.02*(attempt+1))


def settings(path=SETTINGS):
    data = read(path, {})
    extra={'writer':{'protocol':'responses','structured':'json','effort':'auto','maxTokens':6000,'systemPrompt':'','actorAuthorization':'','tokenField':'max_completion_tokens'},'image':{'protocol':'auto','imageModel':'gpt-image-1-mini','quality':'low'},'video':{'protocol':'auto'},'voice':{}}
    return {s: {'mode': 'local', 'url': '', 'model': '', 'key': '', 'voice': 'Thiện Minh', **extra[s], **data.get(s, {})} for s in SLOTS}


def public_settings(path=SETTINGS):
    return {s: {**{k:v for k,v in cfg.items() if k not in ('key','actorAuthorization')}, 'hasKey': bool(cfg.get('key')),'hasActorAuthorization':bool(cfg.get('actorAuthorization'))} for s,cfg in settings(path).items()}


def save_settings(path, patch):
    data = settings(path)
    for slot in SLOTS:
        values = patch.get(slot, {})
        for key in ('mode', 'url', 'model', 'voice','protocol','imageModel','quality','structured','effort','systemPrompt','tokenField'):
            if key in values:
                if not isinstance(values[key], str) or len(values[key]) > (6000 if key=='systemPrompt' else 1000):
                    raise ValueError('Cấu hình quá dài hoặc sai kiểu.')
                data[slot][key] = values[key].strip()
        cfg = data[slot]
        if cfg['mode'] not in ('local', 'api'):
            raise ValueError('Chọn Local hoặc API.')
        protocols={'writer':('auto','responses','chat'),'image':('auto','images','responses'),'voice':('auto',),'video':('auto','videos-json','videos-multipart','gemini-interactions')}
        if cfg.get('protocol','auto') not in protocols[slot] or cfg.get('quality','low') not in ('low','medium','high','auto'):
            raise ValueError('Giao thức hoặc chất lượng không hợp lệ cho phân đoạn này.')
        if slot=='writer':
            if values.get('clearActorAuthorization'):cfg['actorAuthorization']=''
            elif values.get('actorAuthorization'):cfg['actorAuthorization']=text(values['actorAuthorization'],'Header writer',1000)
            if 'maxTokens' in values:
                try:data[slot]['maxTokens']=int(values['maxTokens'])
                except (ValueError,TypeError):raise ValueError('Token budget phải là số nguyên.')
            if not 1500<=data[slot]['maxTokens']<=12000 or cfg['structured'] not in ('json','schema','plain') or cfg['effort'] not in ('auto','none','low','medium','high','xhigh','max'):
                raise ValueError('Writer: token budget1500–12000, chế độ JSON hoặc reasoning không hợp lệ.')
            if '\r' in cfg['actorAuthorization'] or '\n' in cfg['actorAuthorization']:raise ValueError('Header writer không hợp lệ.')
            if cfg['tokenField'] not in ('max_completion_tokens','max_tokens'):raise ValueError('Trường token Chat không hỗ trợ.')
        if cfg['url']:
            url = urlsplit(cfg['url'])
            if url.scheme not in ('https', 'http') or not url.hostname or url.username or url.password or url.query or url.fragment:
                raise ValueError('URL phải là HTTP(S), không chứa key, query hoặc mật khẩu.')
        if values.get('clearKey'):
            cfg['key'] = ''
        elif values.get('key'):
            if not isinstance(values['key'], str) or len(values['key']) > 4000:
                raise ValueError('API key không hợp lệ.')
            cfg['key'] = values['key'].strip()
    backup=ROOT/'.lab-runtime/phase2-settings-before-writer.json'
    if path==SETTINGS and path.exists() and not backup.exists():write(backup,read(path))
    write(path, data)
    return public_settings(path)


def text(value, name, limit=1600):
    if not isinstance(value, str) or not value.strip() or len(value) > limit:
        raise ValueError(f'{name}: thiếu nội dung hoặc quá dài.')
    return value.strip()


def validate_story(data, problem, draft=False,require_board=False):
    """Conservative numeric/quote guard, not a proof of semantic/physical truth."""
    if not isinstance(data, dict) or set(data)-{'title','characters','scenes','storyboard'} or not {'title','characters','scenes'}<=set(data):
        raise ValueError('Kịch bản cần đúng title, characters, scenes.')
    text(data['title'], 'Tiêu đề', 160)
    chars, scenes = data['characters'], data['scenes']
    if not isinstance(chars, list) or not 1 <= len(chars) <= 3 or not isinstance(scenes, list) or not 3 <= len(scenes) <= 8:
        raise ValueError('Cần 1–3 nhân vật và 3–8 cảnh.')
    ids = set()
    for c in chars:
        if set(c) != {'id', 'name', 'description'} or safe_id(c['id']) in ids:
            raise ValueError('Nhân vật thiếu trường hoặc ID trùng.')
        ids.add(c['id']); text(c['name'], 'Tên nhân vật', 100); text(c['description'], 'Ngoại hình', 700)
    allowed_numbers = set(re.findall(r'\d+(?:[.,]\d+)*', problem))
    seen = set(); total = 0
    for s in scenes:
        if set(s) != {'id', 'title', 'seconds', 'speaker', 'visualPrompt', 'dialogue', 'factQuotes'}:
            raise ValueError('Cảnh sai cấu trúc. Không nhận mã thực thi từ AI.')
        sid = safe_id(s['id'])
        if sid in seen or s['speaker'] not in ids:
            raise ValueError('ID cảnh trùng hoặc nhân vật không tồn tại.')
        seen.add(sid)
        dur = s['seconds']
        if isinstance(dur, bool) or not isinstance(dur, (int,float)) or not math.isfinite(dur) or not 2 <= dur <= 12:
            raise ValueError('Mỗi cảnh cần 2–12 giây.')
        total += dur
        text(s['title'], 'Tiêu đề cảnh', 160); text(s['visualPrompt'], 'Prompt hình', 2000)
        line = text(s['dialogue'], 'Lời thoại', 400)
        if not draft and len(line.split()) > 38:
            raise ValueError('Lời thoại quá dài: tối đa 38 từ/cảnh, nên 15–22 từ.')
        if not draft and not set(re.findall(r'\d+(?:[.,]\d+)*', line)).issubset(allowed_numbers):
            raise ValueError('Lời thoại có số không xuất hiện trong đề. Không tự suy ra đáp án.')
        if not isinstance(s['factQuotes'], list) or len(s['factQuotes']) > 12:
            raise ValueError('factQuotes phải là danh sách trích nguyên văn đề.')
        for quote in s['factQuotes']:
            if text(quote, 'Trích dữ kiện', 500) not in problem and not draft:
                raise ValueError('Dữ kiện không khớp nguyên văn đề bài.')
    if not draft and not 28 <= total <= 32:
        raise ValueError('Tổng kịch bản cần 28–32 giây, mục tiêu 30 giây.')
    if not draft and '?' not in scenes[-1]['dialogue']:
        raise ValueError('Cảnh cuối cần nhân vật đặt câu hỏi cho học sinh.')
    if not draft and (require_board or 'storyboard' in data):
        from storyboard import validate
        validate(data.get('storyboard'),scenes)
    return data


def validate_edit(edit, duration):
    def number(key, default, lo, hi):
        v = edit.get(key, default)
        if isinstance(v, bool) or not isinstance(v, (int,float)) or not math.isfinite(v) or not lo <= v <= hi:
            raise ValueError(f'{key} ngoài giới hạn.')
        return v
    start = number('start', 0, 0, duration)
    end = number('end', duration, .1, duration + .01)
    if end - start < .2:
        raise ValueError('Đoạn cắt phải dài ít nhất 0,2 giây.')
    return {'start': start, 'end': end, 'speed': number('speed', 1, .5, 2),
            'volume': number('volume', 1, 0, 1), 'fit': edit.get('fit', 'blur') if edit.get('fit', 'blur') in ('blur','black','crop') else 'blur'}


def fingerprint(*items):
    return hashlib.sha256(json.dumps(items, ensure_ascii=False, sort_keys=True).encode()).hexdigest()[:24]


def story_schema(problem,directed=False):
    # Constrain source quotations at decoding time, rather than asking a small model to copy perfectly.
    quotes=[s.strip() for s in re.split(r'(?<=[.!?])\s+|\n+',problem) if s.strip()]
    string={'type':'string'}
    def obj(properties): return {'type':'object','additionalProperties':False,'properties':properties,'required':list(properties)}
    character=obj({'id':{'type':'string','enum':['nv1','nv2']},'name':string,'description':string})
    scene=obj({'id':{'type':'string','enum':['s1','s2','s3','s4','s5']},'title':string,'seconds':{'type':'integer','const':6},
               'speaker':{'type':'string','enum':['nv1','nv2']},'visualPrompt':string,'dialogue':string,
               'factQuotes':{'type':'array','maxItems':3,'items':{'type':'string','enum':quotes}}})
    props={'title':string,'characters':{'type':'array','minItems':1,'maxItems':2,'items':character},'scenes':{'type':'array','minItems':5,'maxItems':5,'items':scene}}
    if directed:
        from storyboard import schema
        props['storyboard']=schema(['s1','s2','s3','s4','s5'])
    return obj(props)


def project_dir(pid):
    return STORE / safe_id(pid)


def load_project(pid):
    data = read(project_dir(pid) / 'project.json')
    if not data:
        raise ValueError('Không tìm thấy project.')
    return data


def save_project(data):
    write(project_dir(data['id']) / 'project.json', data)


def media_path(pid, name):
    safe_id(pid)
    if not re.fullmatch(r'[a-zA-Z0-9_-]+\.(png|jpg|jpeg|webp|wav|mp3|mp4|webm|mkv|srt)', name):
        raise ValueError('Tên tệp media không hợp lệ.')
    return project_dir(pid) / name


def url(pid, name):
    media_path(pid, name)
    return f'/story-media/{pid}/{name}'
