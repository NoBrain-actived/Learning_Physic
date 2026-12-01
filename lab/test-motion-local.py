"""App worker integration smoke: real local planner/images, cached local narration."""
import json,shutil,sys,time
from pathlib import Path
sys.stdout.reconfigure(encoding='utf-8')
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'story_worker'))
from core import ROOT,read,write,save_project,project_dir,url
from worker import dispatch
from unittest.mock import patch
import models
for name in ('api_image','api_voice','api_video'):
    patch.object(models,name,side_effect=AssertionError('Paid API forbidden in local smoke')).start()
if '--cache-only' in sys.argv:
    for name in ('local_image','local_story','local_voice'):
        patch.object(models,name,side_effect=AssertionError('Model rerun forbidden in cache-only verification')).start()
pid='motion-local-ship-demo';work=project_dir(pid)
if not (work/'project.json').exists():
    source=read(ROOT/'story-projects/1795813452427-41caa7c5/project.json')
    p={k:source[k] for k in ('problem','aspect','quality','story')}
    p.update(id=pid,created=time.time(),renderer='motioncanvas',assetProvider='local',assets={},exports=[])
    from core import DEFAULT_VISUAL_PROMPT
    p['systemPrompt']=DEFAULT_VISUAL_PROMPT
    work.mkdir(exist_ok=True)
    for s in p['story']['scenes']:
        voice=source['assets'][s['id']]['voice'].copy();shutil.copy2(ROOT/'story-projects'/source['id']/voice['file'],work/voice['file']);voice['url']=url(pid,voice['file']);p['assets'][s['id']]={'voice':voice}
    save_project(p)
def progress(t):print(t,flush=True)
for action in ('plan_assets','generate_assets'):
    p=dispatch({'action':action,'projectId':pid},progress)
    print(action+' complete',flush=True)
# Render without re-calling voice; reuse previously generated local speech.
for s in p['story']['scenes']:
    p=dispatch({'action':'generate','projectId':pid,'stage':'video','sceneId':s['id']},progress)
p=dispatch({'action':'merge','projectId':pid,'items':[{'projectId':pid,'file':p['assets'][s['id']]['video']['file']} for s in p['story']['scenes']],'aspect':p['aspect'],'transition':''},progress)
print(json.dumps({'project':pid,'export':p['exports'][0]},ensure_ascii=False),flush=True)
import media,hashlib
film=work/p['exports'][0]['file'];probe=media.probe(film)
assert abs(probe['duration']-30)<.05 and probe['audio']
assert all(a['mode']=='local' for a in p['motionAssets'].values())
checks=[]
for s in p['story']['scenes']:
    clip=p['assets'][s['id']]['video'];report=read(work/('silent-'+clip['hash']+'.mp4.seek.json'))
    assert report['sameTwice'] and report['orderIndependent'] and report['coldEqualsWarm'] and report['frames']==round(s['seconds']*30)
    checks.append(report)
evidence={'project':pid,'film':str(film),'probe':probe,'assets':p['motionAssets'],'engine':'Motion Canvas3.17.2','seek':checks,'paidCalls':0,'voice':'Reused previously generated local VieNeu narration','envUnchanged':hashlib.sha256((ROOT/'.env').read_bytes()).hexdigest().upper()=='8524F404069255A203EE4DACF3B288A70ED0EEDF1A7ED9CC06DDB5105C505E2F'}
assert evidence['envUnchanged'];write(ROOT/'.lab-runtime/motion-local-verification.json',evidence)
from PIL import Image,ImageDraw
sheet=Image.new('RGB',(768*2,432*3),'#161412')
for i,t in enumerate((2,8,14,20,26)):
    target=work/f'qa-frame-{i}.png'
    media.run(['ffmpeg','-y','-v','error','-ss',t,'-i',film,'-frames:v','1','-vf','scale=768:432',target],work/'qa-extract.log')
    with Image.open(target) as image:sheet.paste(image,(i%2*768,i//2*432))
sheet.save(ROOT/'.lab-runtime/motion-local-contact.png')
