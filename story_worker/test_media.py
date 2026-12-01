import tempfile
import unittest
from pathlib import Path
from media import run, probe, montage, caption, scene_clip, canvas


class Rendering(unittest.TestCase):
    def test_actual_trim_speed_transition_audio_and_exact_story_duration(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d); a=p/'a.mp4'; b=p/'b.mp4'
            run(['ffmpeg','-y','-v','error','-f','lavfi','-i','color=c=orange:s=320x180:r=30:d=2',
                 '-f','lavfi','-i','sine=frequency=440:duration=2','-c:v','libx264','-pix_fmt','yuv420p','-c:a','aac','-shortest',a],p/'ffmpeg.log')
            run(['ffmpeg','-y','-v','error','-f','lavfi','-i','color=c=blue:s=180x320:r=30:d=2','-c:v','libx264','-pix_fmt','yuv420p',b],p/'ffmpeg.log')
            out=p/'out.mp4'
            info=montage([{'path':a,'edit':{'start':.5,'end':1.5,'speed':.5,'volume':0,'fit':'crop'}},
                          {'path':b,'edit':{'fit':'blur'}}],out,'16:9','fade',.4)
            self.assertAlmostEqual(info['duration'],3.6,delta=.12)
            self.assertTrue(info['audio']); self.assertEqual((info['width'],info['height']),(1280,720))

    def test_narrated_still_clip_has_caption_and_audio(self):
        from PIL import Image
        with tempfile.TemporaryDirectory() as d:
            p=Path(d); image=p/'image.png'; Image.new('RGB',(768,432),'#25677a').save(image)
            run(['ffmpeg','-y','-v','error','-f','lavfi','-i','sine=frequency=440:duration=1','-c:a','pcm_s16le',p/'voice.wav'],p/'ffmpeg.log')
            w,h=canvas('16:9'); caption(p/'caption.png','Thuyền trưởng','Chúng ta quan sát con tàu nhé?',w,h)
            scene_clip(image,p/'voice.wav',p/'caption.png',p/'clip.mp4',2,'16:9','preview')
            info=probe(p/'clip.mp4'); self.assertAlmostEqual(info['duration'],2,delta=.05); self.assertTrue(info['audio'])


if __name__=='__main__': unittest.main()
