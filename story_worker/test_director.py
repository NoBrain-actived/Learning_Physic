import copy,json,tempfile,unittest
from pathlib import Path
from unittest.mock import Mock,patch
import core,models
from test_story import sample

def directed():
    p=sample();shots=[]
    for i,s in enumerate(p['scenes']):
        shots.append({'id':s['id'],'previous':'start' if not i else p['scenes'][i-1]['id'],'beat':['hook','setup','development','turn','question'][i],
            'shot':['wide','close','detail','medium','close'][i],'purpose':'Discover '+str(i),'action':'Observe event '+str(i),
            'motionNotes':'Enter, observe, then hold '+str(i),'transition':['cut','fade','slide-left','cut','fade'][i],
            'camera':{'from':{'x':0,'y':0,'zoom':1},'to':{'x':.04,'y':0,'zoom':1.1}}})
    p['storyboard']={'logline':'A captain faces a small dilemma and asks the class.','visualBible':'Same captain, palette and ship throughout.','shots':shots};return p

class Director(unittest.TestCase):
    def test_settings_preserve_other_keys_mask_writer_and_backup(self):
        with tempfile.TemporaryDirectory() as tmp:
            f=Path(tmp)/'settings.json';core.write(f,{'image':{'key':'image-secret','model':'unchanged'}})
            core.save_settings(f,{'writer':{'mode':'api','url':'https://provider.example/v1','model':'writer-id','key':'writer-secret','protocol':'responses','structured':'json','effort':'high','maxTokens':6000}})
            self.assertEqual(core.settings(f)['image']['key'],'image-secret');self.assertTrue(core.public_settings(f)['writer']['hasKey']);self.assertNotIn('key',core.public_settings(f)['writer'])
            core.save_settings(f,{'writer':{'key':''}});self.assertEqual(core.settings(f)['writer']['key'],'writer-secret')
    def test_continuity_is_required_for_new_plans_but_legacy_remains_valid(self):
        self.assertEqual(core.validate_story(directed(),'Tàu chạy 18 km/h.',require_board=True),directed())
        core.validate_story(sample(),'Tàu chạy 18 km/h.')
        with self.assertRaises(ValueError):core.validate_story(sample(),'Tàu chạy 18 km/h.',require_board=True)
        bad=directed();bad['storyboard']['shots'][2]['previous']='s1'
        with self.assertRaises(ValueError):core.validate_story(bad,'Tàu chạy 18 km/h.')
    def test_repeated_storyboard_action_is_rejected(self):
        p=directed()
        for s in p['storyboard']['shots']:s['action']='The same unchanged view'
        with self.assertRaises(ValueError):core.validate_story(p,'Tàu chạy 18 km/h.')
    def test_responses_stream_and_chat_are_parsed_without_local_fallback(self):
        cfg={'url':'https://provider.example/v1','key':'secret','model':'writer-id','protocol':'responses','structured':'json','effort':'high','maxTokens':6000}
        response=Mock(ok=True,headers={'Content-Type':'text/event-stream'})
        response.iter_lines.return_value=[b'data: '+json.dumps({'type':'response.output_text.delta','delta':'{"ok":true}'}).encode(),b'data: '+json.dumps({'type':'response.completed','response':{'status':'completed'}}).encode(),b'data: invalid-after-completion']
        session=Mock();session.__enter__=Mock(return_value=session);session.__exit__=Mock(return_value=False);session.post.return_value=response
        with tempfile.TemporaryDirectory() as tmp,patch.object(models,'session_for',return_value=session),patch.object(models,'local_story') as local:
            self.assertEqual(models.api_json('JSON contract','JSON input',{},Path(tmp),lambda _:None,cfg),{'ok':True})
            body=session.post.call_args.kwargs['json'];self.assertTrue(body['stream']);self.assertFalse(body['store']);self.assertEqual(body['reasoning']['effort'],'high');local.assert_not_called()
            response.headers={'Content-Type':'application/json'};response.json.return_value={'choices':[{'finish_reason':'stop','message':{'content':'{"chat":true}'}}]}
            self.assertEqual(models.api_json('JSON','JSON',{},Path(tmp),lambda _:None,{**cfg,'protocol':'chat','effort':'auto'}),{'chat':True})
            self.assertTrue(session.post.call_args.args[0].endswith('/chat/completions'))
    def test_truncation_and_http400_do_not_retry(self):
        cfg={'url':'https://provider.example/v1','key':'secret','model':'writer-id','protocol':'chat'}
        response=Mock(ok=True,headers={'Content-Type':'application/json'});response.json.return_value={'choices':[{'finish_reason':'length','message':{'content':'{"partial":'}}]}
        session=Mock();session.__enter__=Mock(return_value=session);session.__exit__=Mock(return_value=False);session.post.return_value=response
        with tempfile.TemporaryDirectory() as tmp,patch.object(models,'session_for',return_value=session):
            with self.assertRaises(ValueError):models.api_json('JSON','JSON',{},Path(tmp),lambda _:None,cfg)
            self.assertEqual(session.post.call_count,1);self.assertTrue((Path(tmp)/'script-raw.txt').exists())

    def test_schema_is_present_and_deduplicated_in_json_mode(self):
        from writer_contract import compact,guide
        from motion_assets import planner_schema
        raw=planner_schema(sample());small=compact(raw)
        self.assertLess(len(json.dumps(small)),len(json.dumps(raw))/3)
        self.assertIn('keyframes',guide(raw));self.assertIn('$defs',small)
        self.assertEqual(small['type'],'object')

    def test_actor_header_mask_preservation_and_redaction(self):
        with tempfile.TemporaryDirectory() as tmp:
            f=Path(tmp)/'settings.json'
            core.save_settings(f,{'writer':{'actorAuthorization':'header-secret'}})
            public=core.public_settings(f)['writer'];self.assertNotIn('actorAuthorization',public);self.assertTrue(public['hasActorAuthorization'])
            core.save_settings(f,{'writer':{'actorAuthorization':''}});self.assertEqual(core.settings(f)['writer']['actorAuthorization'],'header-secret')
            import requests
            response=requests.Response();response.status_code=400;response._content=b'{"error":{"message":"bad header-secret"}}'
            with self.assertRaises(ValueError) as e:models.checked(response,'WRITER',{'actorAuthorization':'header-secret'})
            self.assertNotIn('header-secret',str(e.exception))

    def test_camera_edit_preserves_art_bible_edit_invalidates_cutouts(self):
        import worker
        from test_worker import StageState
        with tempfile.TemporaryDirectory() as tmp,patch.object(core,'STORE',Path(tmp)):
            p=StageState().project();p['story']=directed();p['renderer']='motioncanvas';p['motionAssets']={'a1':{'hash':'art'}};core.save_project(p)
            story=copy.deepcopy(p['story']);story['storyboard']['shots'][0]['camera']['to']['zoom']=1.2
            result=worker.dispatch({'action':'save','projectId':p['id'],'story':story},lambda _:None)
            self.assertIn('a1',result['motionAssets']);self.assertIn('image',result['assets']['s1']);self.assertIn('voice',result['assets']['s1'])
            story['storyboard']['visualBible']='A new coherent palette'
            result=worker.dispatch({'action':'save','projectId':p['id'],'story':story},lambda _:None)
            self.assertNotIn('motionAssets',result);self.assertNotIn('image',result['assets']['s1']);self.assertIn('voice',result['assets']['s1'])

    def test_actual_loopback_responses_and_chat_no_paid_requests(self):
        import threading
        from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
        calls=[]
        class Handler(BaseHTTPRequestHandler):
            def log_message(self,*_):pass
            def do_POST(self):
                body=json.loads(self.rfile.read(int(self.headers['Content-Length'])));calls.append((self.path,body,self.headers.get('x-openai-actor-authorization')))
                self.send_response(200)
                if self.path.endswith('/responses'):
                    self.send_header('Content-Type','text/event-stream');self.end_headers()
                    for event in ({'type':'response.output_text.delta','delta':'{"ok":true}'},{'type':'response.completed','response':{'status':'completed'}}):self.wfile.write(('data: '+json.dumps(event)+'\n\n').encode())
                else:
                    self.send_header('Content-Type','application/json');self.end_headers();self.wfile.write(b'{"choices":[{"finish_reason":"stop","message":{"content":"{\\"ok\\":true}"}}]}')
        server=ThreadingHTTPServer(('127.0.0.1',0),Handler);thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
        try:
            with tempfile.TemporaryDirectory() as tmp:
                cfg={'url':f'http://127.0.0.1:{server.server_port}/v1','model':'fixture-model','key':'fake-key','actorAuthorization':'fake-header','structured':'json'}
                for protocol in ('responses','chat'):self.assertEqual(models.api_json('JSON contract','source',{'type':'object'},Path(tmp),lambda _:None,{**cfg,'protocol':protocol}),{'ok':True})
            self.assertEqual(len(calls),2);self.assertEqual(calls[0][2],'fake-header');self.assertIn('REQUIRED JSON CONTRACT',calls[0][1]['instructions'])
        finally:server.shutdown();server.server_close();thread.join()

    def test_plan_routes_writer_and_explicit_rewrite_is_latest_cached_project(self):
        import worker
        with tempfile.TemporaryDirectory() as tmp,patch.object(core,'STORE',Path(tmp)),patch.object(worker,'STORE',Path(tmp)):
            cfg=core.settings(Path(tmp)/'missing.json');cfg['writer'].update(mode='api',model='configured-writer',url='https://invalid.example/v1',key='fake-secret')
            with patch.object(worker,'settings',return_value=cfg),patch.object(models,'json_model',return_value=directed()) as writer,patch.object(models,'local_story') as local:
                req={'action':'plan','problem':'Tàu chạy 18 km/h.','renderer':'motioncanvas'}
                first=worker.dispatch(req,lambda _:None);again=worker.dispatch(req,lambda _:None)
                self.assertEqual(first['id'],again['id']);self.assertEqual(writer.call_count,1);local.assert_not_called()
                rewritten=worker.dispatch({**req,'force':True},lambda _:None)
                self.assertNotEqual(first['id'],rewritten['id']);self.assertEqual(worker.dispatch(req,lambda _:None)['id'],rewritten['id']);self.assertEqual(writer.call_count,2)
                self.assertEqual(rewritten['writer']['model'],'configured-writer');self.assertNotIn('key',rewritten['writer'])

    def test_shot_action_edit_changes_actual_image_prompt_and_cache_file(self):
        import worker
        from PIL import Image
        from test_worker import StageState
        prompts=[]
        def draw(prompt,out,*args,**kwargs):prompts.append(prompt);Image.new('RGB',(32,32),'blue').save(out)
        with tempfile.TemporaryDirectory() as tmp,patch.object(core,'STORE',Path(tmp)):
            p=StageState().project();p.update(story=directed(),renderer='motioncanvas',assetProvider='local');core.save_project(p)
            cfg=core.settings(Path(tmp)/'missing.json')
            with patch.object(worker,'settings',return_value=cfg),patch.object(models,'local_image',side_effect=draw):
                result=worker.dispatch({'action':'draw_storyboard','projectId':p['id'],'sceneId':'s1'},lambda _:None);first=result['assets']['s1']['image']['file']
                story=copy.deepcopy(result['story']);story['storyboard']['shots'][0]['action']='Captain notices something and raises the radio'
                worker.dispatch({'action':'save','projectId':p['id'],'story':story},lambda _:None)
                result=worker.dispatch({'action':'draw_storyboard','projectId':p['id'],'sceneId':'s1'},lambda _:None)
                self.assertNotEqual(first,result['assets']['s1']['image']['file']);self.assertIn('raises the radio',prompts[-1]);self.assertEqual(len(prompts),2)

if __name__=='__main__':unittest.main()
