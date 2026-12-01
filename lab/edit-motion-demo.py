"""Explicit editorial corrections for the demo, not an automatic model-repair fallback."""
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'story_worker'))
from core import load_project,write,ROOT
from worker import dispatch
p=load_project('motion-local-ship-demo');spec=p['motionSpec']
if not (ROOT/'.lab-runtime/motion-before-editorial.json').exists():write(ROOT/'.lab-runtime/motion-before-editorial.json',spec)
prompts={
 'env':'Full-bleed panoramic open ocean environment filling the entire frame. Calm flat turquoise sea in the lower half, a distant level horizon, pale blue sky and a few soft clouds above. No blank canvas, white panel, frame, board, people, land or boat.',
 'a1':'One complete side-profile container cargo ship facing right. Long red and navy hull, stacked colorful shipping containers, compact white bridge, funnel and antennas, rich illustrated details. Centered isolated ship on pure white. No sea, sky, people, land, scenery or text.',
 'a2':'One friendly expressive captain with oversized head, blue uniform, red cap, white shirt and navy jacket. Full body holding a small radio, warm smile, clear silhouette. Centered on pure white. No ship, deck, scenery, panels or text.'}
for asset in spec['assets']:asset['prompt']=prompts[asset['id']]
for i,s in enumerate(spec['scenes']):
 for l in s['layers']:
  if l['asset']=='a1':
   # Inspected generated ship has its bow on the left; stage it moving left.
   l['from'].update(x=-.08+i*.06,y=.05,size=.26,rotation=0);l['to'].update(x=-.5,y=.05,size=.26,rotation=0);l['easing']='linear'
   if i==4:l['from']['x']=-.5;l['to']=l['from'].copy();l['easing']='hold'
  else:
   l['from'].update(x=.57,y=-.15,size=.56,rotation=-2 if i in (1,4) else 0);l['to']={**l['from'],'rotation':2 if i in (1,4) else 0};l['easing']='smooth' if i in (1,4) else 'hold'
dispatch({'action':'save_motion','projectId':p['id'],'motionSpec':spec},lambda _:None)
write(ROOT/'.lab-runtime/motion-editorial-note.json',{'project':p['id'],'editedBy':'developer, explicitly','changes':['Remove white canvas / compound scene from asset prompts','Add qualitative sprite staging; original Qwen plan was all hold'],'aiReruns':0,'verifiedPhysics':False})
