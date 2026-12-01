import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'story_worker'))
from test_story import sample
from core import project_dir, save_project, url
from media import run, caption, scene_clip, canvas
from PIL import Image
p=project_dir('qa-phase2'); p.mkdir(parents=True,exist_ok=True)
Image.new('RGB',(768,432),'#205765').save(p/'test.png')
run(['ffmpeg','-y','-v','error','-f','lavfi','-i','sine=frequency=440:duration=1','-c:a','pcm_s16le',p/'test.wav'],p/'ffmpeg.log')
w,h=canvas('16:9');caption(p/'caption.png','Kiểm thử','Đây là dữ liệu kiểm thử giao diện.',w,h)
scene_clip(p/'test.png',p/'test.wav',p/'caption.png',p/'test.mp4',2,'16:9','preview')
story=sample();story['title']='Kiểm thử giao diện · fixture'
assets={s['id']:{'image':{'file':'test.png','url':url('qa-phase2','test.png'),'hash':'qa','mode':'fixture'},'voice':{'file':'test.wav','url':url('qa-phase2','test.wav'),'hash':'qa','mode':'fixture'},'video':{'file':'test.mp4','url':url('qa-phase2','test.mp4'),'hash':'qa','mode':'fixture','duration':2}} for s in story['scenes']}
save_project({'id':'qa-phase2','created':1,'problem':'Tàu chạy 18 km/h.','aspect':'16:9','quality':'preview','story':story,'assets':assets,'exports':[]})
print('Fixture ready')
