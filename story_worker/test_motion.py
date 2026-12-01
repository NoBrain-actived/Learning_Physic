import copy
import unittest
import tempfile
from pathlib import Path
from unittest.mock import patch
from PIL import Image
import motion_pipeline as pipeline
from motion_assets import validate,schema
from test_story import sample

def example():
    a={'x':-.4,'y':0,'size':.3,'rotation':0};b={**a,'x':.4}
    return {'assets':[{'id':'sea','role':'background','prompt':'Empty calm ocean'},{'id':'ship','role':'object','prompt':'Cargo ship isolated'}],
            'scenes':[{'id':s['id'],'background':'sea','layers':[{'asset':'ship','from':a.copy(),'to':b.copy(),'easing':'linear'}]} for s in sample()['scenes']]}

class MotionContract(unittest.TestCase):
    def test_valid_dynamic_assets_and_all_scenes(self):self.assertEqual(validate(example(),sample()),example())
    def test_no_arbitrary_code_paths_or_missing_scene(self):
        for change in ('code','path','missing','nonfinite'):
            s=copy.deepcopy(example())
            if change=='code':s['scenes'][0]['layers'][0]['js']='fetch(secret)'
            elif change=='path':s['assets'][1]['id']='../escape'
            elif change=='missing':s['scenes'].pop()
            else:s['scenes'][0]['layers'][0]['to']['x']=float('nan')
            with self.assertRaises(ValueError):validate(s,sample())
    def test_schema_is_bounded(self):self.assertEqual(schema(sample())['properties']['assets']['maxItems'],6)

    def project(self):return {'id':'test-motion','problem':'Tàu chạy 18 km/h.','story':sample(),'motionSpec':example(),'motionAssets':{},'assets':{'s1':{'voice':{'hash':'voice','file':'voice.wav'},'video':{'hash':'old'}}},'exports':[{}],'assetProvider':'local','aspect':'16:9','quality':'preview'}

    def test_motion_edit_keeps_art_and_voice_but_invalidates_clips(self):
        p=self.project();p['motionAssets']={'ship':{'hash':'art'}}
        changed=copy.deepcopy(p['motionSpec']);changed['scenes'][0]['layers'][0]['to']['x']=.7
        pipeline.update(p,changed)
        self.assertEqual(p['motionAssets']['ship']['hash'],'art');self.assertIn('voice',p['assets']['s1']);self.assertNotIn('video',p['assets']['s1']);self.assertEqual(p['exports'],[])

    def test_prompt_edit_invalidates_only_changed_asset(self):
        p=self.project();p['motionAssets']={'ship':{'hash':'ship'},'sea':{'hash':'sea'}}
        changed=copy.deepcopy(p['motionSpec']);changed['assets'][1]['prompt']='Different cargo ship'
        pipeline.update(p,changed);self.assertEqual(set(p['motionAssets']),{'sea'})

    def test_local_default_never_calls_configured_image_api_and_reuses_cache(self):
        p=self.project()
        cfg={'image':{'mode':'api','model':'paid','key':'test-secret','url':'https://invalid.example'}}
        def local(_prompt,out,*args,**kwargs):Image.new('RGB',(64,64),'white').save(out)
        def cutout(raw,out):Image.new('RGBA',(32,32),(255,0,0,255)).save(out);return {'fixture':True}
        with tempfile.TemporaryDirectory() as tmp,patch.object(pipeline,'settings',return_value=cfg),patch.object(pipeline,'save_project'),patch.object(pipeline,'media_path',side_effect=lambda pid,name:Path(tmp)/name),patch.object(pipeline.models,'local_image',side_effect=local) as images,patch.object(pipeline.models,'api_image') as api,patch.object(pipeline.motion,'cutout',side_effect=cutout):
            pipeline.artwork(p,Path(tmp),lambda _:None);pipeline.artwork(p,Path(tmp),lambda _:None)
            self.assertEqual(images.call_count,2);api.assert_not_called()
            changed=copy.deepcopy(p['motionSpec']);changed['scenes'][0]['layers'][0]['to']['rotation']=10;pipeline.update(p,changed)
            pipeline.artwork(p,Path(tmp),lambda _:None);self.assertEqual(images.call_count,2)

    def test_invalid_spec_rejected_before_any_model_call(self):
        p=self.project();p['motionSpec']['scenes']=[]
        with patch.object(pipeline.models,'local_image') as image:
            with self.assertRaises(ValueError):pipeline.artwork(p,Path('.'),lambda _:None)
            image.assert_not_called()

    def test_video_renderer_bypasses_video_api_and_caches_export(self):
        p=self.project()
        def run(args,*_):Path(args[-1]).write_bytes(b'silent fixture')
        def mux(_video,_voice,out,*_):out.write_bytes(b'mux fixture')
        with tempfile.TemporaryDirectory() as tmp,patch.object(pipeline,'save_project'),patch.object(pipeline.motion,'payload',return_value={'duration':6}),patch.object(pipeline.media,'probe',return_value={'duration':3}),patch.object(pipeline.media,'run',side_effect=run) as render,patch.object(pipeline.media,'motion_voice',side_effect=mux) as voices,patch.object(pipeline.models,'api_video') as api,patch.object(pipeline.models,'local_story') as writer:
            req={'stage':'video','sceneId':'s1'}
            pipeline.handle('generate',req,p,Path(tmp),lambda _:None,None)
            pipeline.handle('generate',req,p,Path(tmp),lambda _:None,None)
            self.assertEqual(render.call_count,1);self.assertEqual(voices.call_count,1);api.assert_not_called();writer.assert_not_called()

    def test_explicit_redraw_seed_is_saved_even_if_model_fails(self):
        p=self.project();saved=[]
        with tempfile.TemporaryDirectory() as tmp,patch.object(pipeline,'settings',return_value={'image':{}}),patch.object(pipeline,'save_project',side_effect=lambda p:saved.append(copy.deepcopy(p))),patch.object(pipeline.models,'local_image',side_effect=ValueError('Drawing failed')):
            with self.assertRaises(ValueError):pipeline.artwork(p,Path(tmp),lambda _:None,selected='ship',force=True)
            self.assertEqual(saved[-1]['assetVariations']['ship'],1)

    def test_planner_uses_fixed_keys_and_normalizes_without_inventing_motion(self):
        import motion_assets as m
        contract=m.planner_schema(sample())
        self.assertFalse(contract['properties']['scenes']['properties']['s1']['additionalProperties'])
        slots={k:None for k in ('a1','a2','a3','a4','a5')};layer=example()['scenes'][0]['layers'][0].copy();layer.pop('asset')
        wire={'background':'Empty sea','assets':{**slots,'a1':{'role':'object','prompt':'Ship'}},'scenes':{s['id']:{**slots,'a1':layer} for s in sample()['scenes']}}
        result=m.from_planner(wire,sample())
        self.assertEqual(result['scenes'][0]['layers'],[{'asset':'a1',**layer}]);self.assertEqual(len(result['assets']),2)

    def test_rejected_draft_blocks_old_valid_plan_without_retrying_model(self):
        p=self.project();p['motionDraft']=example();p['motionDraft']['scenes'][0]['layers']*=2
        with patch.object(pipeline.models,'local_story') as writer:
            with self.assertRaises(ValueError):pipeline.plan(p,Path('.'),lambda _:None)
            writer.assert_not_called()
        with self.assertRaises(ValueError):pipeline.motion.payload(p,'s1')
        pipeline.update(p,example());self.assertNotIn('motionDraft',p)

    def test_all_still_plan_cannot_be_exported_as_motion(self):
        p=self.project()
        for s in p['motionSpec']['scenes']:
            for l in s['layers']:l['easing']='hold'
        with patch.object(pipeline.models,'local_story') as writer:
            with self.assertRaises(ValueError):pipeline.plan(p,Path('.'),lambda _:None)
            writer.assert_not_called()

if __name__=='__main__':unittest.main()
