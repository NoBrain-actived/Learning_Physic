"""Direction describes continuity and staging, never executable code or a solver."""
import math
SHOTS=('wide','medium','close','detail','over-shoulder')
TRANSITIONS=('cut','fade','slide-left')

def camera(value):
    if not isinstance(value,dict) or set(value)!={'from','to'}:raise ValueError('Camera cần from/to.')
    for p in value.values():
        if not isinstance(p,dict) or set(p)!={'x','y','zoom'}:raise ValueError('Camera cần x,y,zoom.')
        for k,lo,hi in [('x',-.2,.2),('y',-.2,.2),('zoom',1,1.3)]:
            v=p[k]
            if isinstance(v,bool) or not isinstance(v,(int,float)) or not math.isfinite(v) or not lo<=v<=hi:raise ValueError('Camera ngoài giới hạn.')

def validate(board,scenes):
    from core import text
    if not isinstance(board,dict) or set(board)!={'logline','visualBible','shots'}:raise ValueError('Thiếu storyboard liền mạch: cần logline,visualBible,shots.')
    text(board['logline'],'Ý tưởng câu chuyện',500);text(board['visualBible'],'Visual bible',1800)
    shots=board['shots']
    if not isinstance(shots,list) or len(shots)!=len(scenes):raise ValueError('Storyboard phải đủ cảnh.')
    for i,(shot,scene) in enumerate(zip(shots,scenes)):
        if not isinstance(shot,dict) or set(shot)!={'id','previous','beat','shot','purpose','action','motionNotes','camera','transition'}:raise ValueError('Storyboard shot sai schema.')
        if shot['id']!=scene['id'] or shot['previous']!=('start' if i==0 else scenes[i-1]['id']):raise ValueError('Storyboard mất liên kết với cảnh trước.')
        if shot['beat'] not in ('hook','setup','development','turn','question') or shot['shot'] not in SHOTS or shot['transition'] not in TRANSITIONS:raise ValueError('Nhịp kể/góc máy/chuyển cảnh không hỗ trợ.')
        for key in ('purpose','action','motionNotes'):text(shot[key],key,900)
        camera(shot['camera'])
    if shots[0]['beat']!='hook' or shots[-1]['beat']!='question' or len({s['action'].strip().casefold() for s in shots})<3:
        raise ValueError('Storyboard cần mở nút, phát triển hành động khác nhau và kết bằng câu hỏi; không lặp một cảnh.')
    return board

def schema(ids):
    def obj(props):return {'type':'object','additionalProperties':False,'properties':props,'required':list(props)}
    string={'type':'string'};pose=obj({k:{'type':'number'} for k in ('x','y','zoom')})
    shot=obj({'id':{'type':'string','enum':ids},'previous':{'type':'string','enum':['start',*ids]},'beat':{'type':'string','enum':['hook','setup','development','turn','question']},
        'shot':{'type':'string','enum':list(SHOTS)},'purpose':string,'action':string,'motionNotes':string,'camera':obj({'from':pose,'to':pose}),'transition':{'type':'string','enum':list(TRANSITIONS)}})
    return obj({'logline':string,'visualBible':string,'shots':{'type':'array','minItems':len(ids),'maxItems':len(ids),'items':shot}})
