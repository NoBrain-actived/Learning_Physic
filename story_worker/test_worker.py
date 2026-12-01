import copy
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from PIL import Image
import core
import models
import media
from test_story import sample
from worker import dispatch


class StageState(unittest.TestCase):
    def project(self):
        p={'id':'test-project','created':1,'problem':'Tàu chạy 18 km/h.','aspect':'16:9','quality':'preview','systemPrompt':core.DEFAULT_VISUAL_PROMPT,'story':sample(),'assets':{},'exports':[]}
        for s in p['story']['scenes']:
            p['assets'][s['id']]={kind:{'file':kind+'.png','hash':'old','url':'/old'} for kind in ('image','video','voice')}
        core.save_project(p);return p

    def test_edit_reference_immediately_invalidates_dependent_images_and_clips(self):
        with tempfile.TemporaryDirectory() as d,patch.object(core,'STORE',Path(d)):
            p=self.project();story=copy.deepcopy(p['story']);story['scenes'][0]['visualPrompt']='An updated ship composition.'
            updated=dispatch({'action':'save','projectId':p['id'],'story':story},lambda _:None)
            for a in updated['assets'].values():
                self.assertNotIn('image',a);self.assertNotIn('video',a);self.assertIn('voice',a)

    def test_interrupted_image_is_not_promoted_or_reused_as_success(self):
        with tempfile.TemporaryDirectory() as d,patch.object(core,'STORE',Path(d)):
            p=self.project();p['assets']={};core.save_project(p)
            cfg=core.settings(Path(d)/'test-settings.json');cfg['image']['mode']='api'
            calls=[]
            def image(_prompt,out,_cfg,**kwargs):
                calls.append(out)
                if len(calls)==1: out.write_bytes(b'partial-download');raise OSError('interrupted')
                Image.new('RGB',(32,32),'blue').save(out)
            with patch('worker.settings',return_value=cfg),patch.object(models,'api_image',side_effect=image):
                req={'action':'generate','projectId':p['id'],'stage':'image','sceneId':'s1'}
                with self.assertRaises(OSError):dispatch(req,lambda _:None)
                self.assertFalse(core.load_project(p['id'])['assets'].get('s1',{}).get('image'))
                self.assertEqual(len(list(core.project_dir(p['id']).glob('image-*.png'))),1)
                self.assertTrue(next(core.project_dir(p['id']).glob('image-*.png')).stem.endswith('-part'))
                updated=dispatch(req,lambda _:None)
                self.assertEqual(len(calls),2);self.assertTrue(core.media_path(p['id'],updated['assets']['s1']['image']['file']).exists())

    def test_independent_camera_mode_has_no_first_scene_dependency(self):
        with tempfile.TemporaryDirectory() as d,patch.object(core,'STORE',Path(d)):
            p=self.project();p['referenceMode']='independent';core.save_project(p)
            story=copy.deepcopy(p['story']);story['scenes'][0]['visualPrompt']='A different camera view.'
            updated=dispatch({'action':'save','projectId':p['id'],'story':story},lambda _:None)
            self.assertNotIn('image',updated['assets']['s1']);self.assertIn('image',updated['assets']['s2']);self.assertIn('video',updated['assets']['s2'])

    def test_switching_reference_mode_keeps_script_and_voices_without_writer_call(self):
        with tempfile.TemporaryDirectory() as d,patch.object(core,'STORE',Path(d)),patch.object(models,'local_story') as writer:
            p=self.project()
            updated=dispatch({'action':'save','projectId':p['id'],'story':p['story'],'referenceMode':'independent'},lambda _:None)
            self.assertEqual(updated['referenceMode'],'independent');self.assertEqual(updated['story'],p['story']);writer.assert_not_called()
            for a in updated['assets'].values(): self.assertIn('voice',a);self.assertNotIn('image',a);self.assertNotIn('video',a)

    def test_full_pipeline_exports_film_and_second_run_reuses_all_stages(self):
        with tempfile.TemporaryDirectory() as d,patch.object(core,'STORE',Path(d)):
            p=self.project();p['assets']={}
            for i,s in enumerate(p['story']['scenes']):
                s['visualPrompt']+=' '+['Wide deck.','Close-up of captain.','Cabin interior.','View of ocean.','Captain asks a question.'][i]
                s['dialogue']=['Này, ','Bạn ơi, ','Nhìn kìa, ','Cùng xem, ','Hãy nghĩ xem, '][i]+s['dialogue']
            core.save_project(p)
            def image(_prompt,out,*args,**kwargs): Image.new('RGB',(32,32),'blue').save(out)
            def voice(_line,out,*args):out.write_bytes(b'fixture')
            def clip(_im,_audio,_caption,out,*args):out.write_bytes(b'fixture')
            def merge(_items,out,*args):out.write_bytes(b'fixture');return {'duration':30,'width':1280,'height':720,'audio':True}
            cfg=core.settings(Path(d)/'test-settings.json')
            with patch('worker.settings',return_value=cfg),patch.object(models,'local_image',side_effect=image) as images,patch.object(models,'local_voice',side_effect=voice) as voices,patch.object(media,'scene_clip',side_effect=clip) as clips,patch.object(media,'probe',return_value={'duration':6,'width':768,'height':432,'audio':True}),patch.object(media,'montage',side_effect=merge) as merges:
                req={'action':'generate','projectId':p['id'],'stage':'all'}
                first=dispatch(req,lambda _:None);self.assertEqual(len(first['exports']),1)
                dispatch(req,lambda _:None)
                self.assertEqual(images.call_count,5);self.assertEqual(voices.call_count,5);self.assertEqual(clips.call_count,5);self.assertEqual(merges.call_count,1)
                progress_calls=[]
                def interrupted(message):
                    progress_calls.append(message)
                    if len(progress_calls)==3:raise RuntimeError('Interrupted cached run')
                with self.assertRaises(RuntimeError):dispatch(req,interrupted)
                saved=core.load_project(p['id'])
                self.assertTrue(all(a.get('video') for a in saved['assets'].values()))
                self.assertEqual(len(saved['exports']),1)


if __name__=='__main__':unittest.main()
