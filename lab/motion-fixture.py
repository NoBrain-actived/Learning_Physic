"""Technical renderer fixture, deliberately not presented as AI artwork."""
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'story_worker'))
from PIL import Image,ImageDraw
from core import ROOT,write,read,save_project,url
from media import caption
work=ROOT/'story-projects/qa-motion';work.mkdir(exist_ok=True)
bg=Image.new('RGB',(768,432),'#c9e5db');d=ImageDraw.Draw(bg);d.rectangle((0,200,768,432),fill='#518d9b');bg.save(work/'sea.png')
ship=Image.new('RGBA',(320,160));d=ImageDraw.Draw(ship);d.polygon([(10,95),(310,95),(260,150),(55,150)],fill='#a34d35',outline='black',width=4);d.rectangle((200,30,270,95),fill='#e4c688',outline='black',width=3);ship.save(work/'ship.png')
caption(work/'caption.png','Kiểm tra renderer','Asset di chuyển độc lập; nền giữ nguyên.',768,432)
a={'x':-.5,'y':-.15,'size':.3,'rotation':0};b={**a,'x':.5}
p={'version':1,'width':768,'height':432,'fps':30,'duration':2,'assets':{'sea':{'url':'/story-media/qa-motion/sea.png','width':768,'height':432},'ship':{'url':'/story-media/qa-motion/ship.png','width':320,'height':160}},'scene':{'id':'s1','background':'sea','layers':[{'asset':'ship','from':a,'to':b,'easing':'linear'}]},'caption':'/story-media/qa-motion/caption.png','notice':'Technical fixture'}
write(ROOT/'.lab-runtime/motion-fixture.json',p)
import shutil,time
source=read(ROOT/'story-projects/1795813452427-41caa7c5/project.json')
project={'id':'qa-motion','created':time.time(),'problem':source['problem'],'aspect':'16:9','quality':'preview','story':source['story'],'assets':{},'exports':[],
         'renderer':'motioncanvas','assetProvider':'local','systemPrompt':'Technical fixture, simple shapes.',
         'motionSpec':{'assets':[{'id':'sea','role':'background','prompt':'Technical sea fixture'},{'id':'ship','role':'object','prompt':'Technical ship fixture'}],
                       'scenes':[{**p['scene'],'id':s['id']} for s in source['story']['scenes']]},
         'motionAssets':{aid:{**asset,'file':aid+'.png','hash':'fixture-'+aid,'mode':'local','role':'background' if aid=='sea' else 'object'} for aid,asset in p['assets'].items()}}
for s in source['story']['scenes']:
    voice=source['assets'][s['id']]['voice'].copy();shutil.copy2(ROOT/'story-projects'/source['id']/voice['file'],work/voice['file']);voice['url']=url('qa-motion',voice['file']);project['assets'][s['id']]={'voice':voice}
save_project(project)
