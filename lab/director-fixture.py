"""Technical QA fixture only. No new model artwork or API requests."""
import copy,shutil,sys,time
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'story_worker'))
from core import ROOT,load_project,save_project,project_dir,write,url
from test_director import directed
import motion_assets
p=copy.deepcopy(load_project('qa-motion'));old=project_dir(p['id']);p['id']='qa-directed';work=project_dir(p['id']);work.mkdir(exist_ok=True)
for f in old.glob('*.png'):shutil.copy2(f,work/f.name)
for f in old.glob('*.wav'):shutil.copy2(f,work/f.name)
p['story']['storyboard']=directed()['storyboard'];p.update(created=time.time(),requiresStoryboard=True,exports=[],writer={'mode':'api','model':'technical-fixture','protocol':'responses','effort':'high'})
for i,s in enumerate(p['story']['storyboard']['shots']):s['camera']['to'].update(x=.03,zoom=1.03+i*.03)
p['story']['storyboard']['shots'][0]['transition']='fade'
for a in p['motionAssets'].values():a['url']=url(p['id'],a['file'])
for a in p['assets'].values():
 for stage in ('image','voice','video'):
  if stage in a:a[stage]['url']=url(p['id'],a[stage]['file'])
for i,s in enumerate(p['motionSpec']['scenes']):
 l=s['layers'][0];l['depth']=.7;l['easing']='smooth'
 l['keyframes']=[{'at':0,'pose':l['from'].copy(),'opacity':0},{'at':.2,'pose':l['from'].copy(),'opacity':1},{'at':.75,'pose':l['to'].copy(),'opacity':1},{'at':1,'pose':l['to'].copy(),'opacity':1}]
save_project(p);write(ROOT/'.lab-runtime/director-fixture.json',motion_assets.payload(p,'s1'))
