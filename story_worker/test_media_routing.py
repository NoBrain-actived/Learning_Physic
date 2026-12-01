import base64
import io
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch, Mock
from PIL import Image
import requests
import models
import core
from worker import dispatch
import test_worker


class RoutingAndStyle(unittest.TestCase):
    def test_gemini_interactions_uses_google_api_key_and_normalizes_endpoint(self):
        cfg={
            'url':'https://generativelanguage.googleapis.com/v1beta/interactions',
            'model':'gemini-omni-1.2-flash',
            'key':'gemini-secret',
            'protocol':'gemini-interactions',
        }
        with models.session_for(cfg) as session:
            self.assertEqual(session.headers.get('x-goog-api-key'),'gemini-secret')
            self.assertIsNone(session.headers.get('Authorization'))
        self.assertEqual(
            models.endpoint(cfg,'models'),
            'https://generativelanguage.googleapis.com/v1beta/models',
        )

    def test_gemini_catalog_reads_model_names(self):
        response=Mock(ok=True)
        response.json.return_value={
            'models':[{'name':'models/gemini-omni-1.2-flash'}],
        }
        session=Mock()
        session.__enter__=Mock(return_value=session)
        session.__exit__=Mock(return_value=False)
        session.get.return_value=response
        cfg={
            'url':'https://generativelanguage.googleapis.com/v1beta',
            'model':'gemini-omni-1.2-flash',
            'key':'gemini-secret',
            'protocol':'gemini-interactions',
        }
        with patch.object(models,'session_for',return_value=session):
            result=models.check_models('video',cfg)
        self.assertEqual(result['models'],['gemini-omni-1.2-flash'])
        self.assertEqual(session.get.call_args.args[0],'https://generativelanguage.googleapis.com/v1beta/models')
        self.assertNotIn('Model ID hiện tại không có',result['warnings'])

    def test_mainline_uses_responses_image_tool_and_system_direction(self):
        buf=io.BytesIO();Image.new('RGB',(32,32),'blue').save(buf,format='PNG')
        response=Mock(ok=True);response.json.return_value={'status':'completed','output':[{'type':'image_generation_call','result':base64.b64encode(buf.getvalue()).decode()}]}
        session=Mock();session.__enter__=Mock(return_value=session);session.__exit__=Mock(return_value=False);session.post.return_value=response
        cfg={'url':'https://api.openai.com/v1','model':'gpt-6.2-astra','key':'private-secret','imageModel':'gpt-image-1-mini','quality':'low'}
        with tempfile.TemporaryDirectory() as d,patch.object(models,'session_for',return_value=session):
            models.api_image('Captain on ship',Path(d)/'out.png',cfg,system_prompt='Thick black outlines, no 3D')
            args,kw=session.post.call_args
            self.assertEqual(args[0],'https://api.openai.com/v1/responses')
            self.assertEqual(kw['json']['tools'][0]['model'],'gpt-image-1-mini')
            self.assertIn('no 3D',kw['json']['instructions']);self.assertFalse(kw['json']['store'])

    def test_provider_error_has_useful_detail_without_secret(self):
        response=requests.Response();response.status_code=400
        response._content=b'{"error":{"message":"Invalid model private-secret sk-abcdef; see https://example.com?key=oops", "param":"model","code":"unsupported_model"}}'
        with self.assertRaises(ValueError) as raised:models.checked(response,slot='IMAGE',cfg={'key':'private-secret'})
        msg=str(raised.exception);self.assertIn('unsupported_model',msg);self.assertIn('model',msg);self.assertNotIn('private-secret',msg);self.assertNotIn('sk-abcdef',msg);self.assertNotIn('key=oops',msg)

    def test_text_model_video_is_rejected_before_a_billable_request(self):
        with patch.object(models,'session_for') as session:
            with self.assertRaisesRegex(ValueError,'model video'):
                models.api_video('scene',Path('unused.png'),Path('unused.mp4'),{'url':'https://api.openai.com/v1','model':'gpt-6.2-astra','key':'secret'},'16:9',lambda _:None)
            session.assert_not_called()

    def test_gemini_video_rejects_non_omni_model_before_request(self):
        with self.assertRaisesRegex(ValueError,'Gemini Omni'):
            models.validate_video_config({
                'url':'https://generativelanguage.googleapis.com/v1beta',
                'model':'gemini-3.8-flash','key':'secret','protocol':'gemini-interactions',
            })

    def test_style_edit_preserves_voice_and_invalidates_visuals_without_writer(self):
        with tempfile.TemporaryDirectory() as d,patch.object(core,'STORE',Path(d)),patch.object(models,'local_story') as writer:
            p=test_worker.StageState().project();p['systemPrompt']='old art';core.save_project(p)
            updated=dispatch({'action':'save','projectId':p['id'],'story':p['story'],'systemPrompt':'Thick black outlines, no 3D'},lambda _:None)
            self.assertEqual(updated['systemPrompt'],'Thick black outlines, no 3D');writer.assert_not_called()
            for asset in updated['assets'].values():self.assertIn('voice',asset);self.assertNotIn('image',asset);self.assertNotIn('video',asset)

    def test_generate_all_checks_invalid_video_before_creating_any_images(self):
        with tempfile.TemporaryDirectory() as d,patch.object(core,'STORE',Path(d)):
            p=test_worker.StageState().project();cfg=core.settings(Path(d)/'missing-settings.json')
            cfg['video'].update(mode='api',url='https://api.openai.com/v1',model='gpt-6.2-astra',key='test')
            with patch('worker.settings',return_value=cfg),patch.object(models,'local_image') as images,patch.object(models,'api_image') as remote:
                with self.assertRaisesRegex(ValueError,'model video'):dispatch({'action':'generate','projectId':p['id'],'stage':'all'},lambda _:None)
                images.assert_not_called();remote.assert_not_called()

    def test_model_check_is_read_only_and_normalizes_full_endpoint(self):
        response=Mock(ok=True);response.json.return_value={'data':[{'id':'gpt-6.2-astra'},{'id':'gpt-image-1-mini'}]}
        session=Mock();session.__enter__=Mock(return_value=session);session.__exit__=Mock(return_value=False);session.get.return_value=response
        cfg={'url':'https://api.openai.com/v1/responses','model':'gpt-6.2-astra','key':'test','imageModel':'gpt-image-1-mini'}
        with patch.object(models,'session_for',return_value=session):
            result=models.check_models('image',cfg)
            self.assertEqual(result['protocol'],'responses');self.assertIn('gpt-image-1-mini',result['imageModels']);session.post.assert_not_called()
            self.assertEqual(session.get.call_args.args[0],'https://api.openai.com/v1/models')


if __name__=='__main__':unittest.main()
