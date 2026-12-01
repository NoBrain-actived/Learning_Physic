import base64
import io
import json
import tempfile
import threading
import unittest
import wave
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from PIL import Image
from models import api_image, api_voice, api_video


class Adapters(unittest.TestCase):
    def test_gemini_interactions_uri_video_without_paid_request(self):
        video=b'fixture-gemini-uri-video';owner=self;calls=[]
        class Handler(BaseHTTPRequestHandler):
            def log_message(self,*args):pass
            def reply(self,body,ctype='application/json'):
                self.send_response(200);self.send_header('Content-Type',ctype);self.end_headers();self.wfile.write(body)
            def do_POST(self):
                self.rfile.read(int(self.headers['Content-Length']));calls.append(('POST',self.path))
                owner.assertEqual(self.headers.get('x-goog-api-key'),'gemini-secret')
                uri=f'http://127.0.0.1:{self.server.server_port}/v1beta/files/file-123'
                self.reply(json.dumps({'status':'completed','output_video':{'type':'video','uri':uri}}).encode())
            def do_GET(self):
                calls.append(('GET',self.path));owner.assertEqual(self.headers.get('x-goog-api-key'),'gemini-secret')
                if self.path=='/v1beta/files/file-123':self.reply(b'{"state":"ACTIVE"}')
                elif self.path=='/v1beta/files/file-123:download?alt=media':self.reply(video,'video/mp4')
                else:self.send_response(404);self.end_headers()
        server=ThreadingHTTPServer(('127.0.0.1',0),Handler);thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
        try:
            cfg={'url':f'http://127.0.0.1:{server.server_port}/v1beta','model':'gemini-omni-1.2-flash','key':'gemini-secret','protocol':'gemini-interactions'}
            with tempfile.TemporaryDirectory() as d:
                p=Path(d);Image.new('RGB',(32,32),'orange').save(p/'image.png')
                try:api_video('gentle movement',p/'image.png',p/'video.mp4',cfg,'16:9',lambda _:None)
                except Exception as exc:self.fail(f'Gemini URI delivery failed: {exc}')
                self.assertEqual((p/'video.mp4').read_bytes(),video)
            self.assertEqual(calls,[('POST','/v1beta/interactions'),('GET','/v1beta/files/file-123'),('GET','/v1beta/files/file-123:download?alt=media')])
        finally:server.shutdown();server.server_close();thread.join()

    def test_gemini_interactions_inline_video_without_paid_request(self):
        video=b'fixture-gemini-video';owner=self
        class Handler(BaseHTTPRequestHandler):
            def log_message(self,*args):pass
            def do_POST(self):
                raw=self.rfile.read(int(self.headers['Content-Length']))
                if self.path!='/v1beta/interactions':
                    self.send_response(404);self.end_headers();return
                body=json.loads(raw)
                owner.assertEqual(self.headers.get('x-goog-api-key'),'gemini-secret')
                owner.assertIsNone(self.headers.get('Authorization'))
                owner.assertEqual(body['model'],'gemini-omni-1.2-flash')
                owner.assertEqual(body['input'][0]['type'],'image')
                owner.assertEqual(body['input'][0]['mime_type'],'image/png')
                owner.assertEqual(body['input'][1],{'type':'text','text':'gentle movement'})
                owner.assertEqual(body['response_format'],{
                    'type':'video','delivery':'uri','duration':'8s',
                    'resolution':'720p','aspect_ratio':'9:16',
                })
                payload={'status':'completed','steps':[{'type':'model_output','content':[
                    {'type':'video','mime_type':'video/mp4','data':base64.b64encode(video).decode()}
                ]}]}
                raw=json.dumps(payload).encode();self.send_response(200)
                self.send_header('Content-Type','application/json');self.end_headers();self.wfile.write(raw)
        server=ThreadingHTTPServer(('127.0.0.1',0),Handler);thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
        try:
            cfg={'url':f'http://127.0.0.1:{server.server_port}/v1beta','model':'gemini-omni-1.2-flash','key':'gemini-secret','protocol':'gemini-interactions'}
            with tempfile.TemporaryDirectory() as d:
                p=Path(d);Image.new('RGB',(32,32),'orange').save(p/'image.png')
                try:api_video('gentle movement',p/'image.png',p/'video.mp4',cfg,'9:16',lambda _:None)
                except Exception as exc:self.fail(f'Gemini Interactions request failed: {exc}')
                self.assertEqual((p/'video.mp4').read_bytes(),video)
        finally:server.shutdown();server.server_close();thread.join()

    def test_actual_http_protocols_without_paid_requests(self):
        png=io.BytesIO();Image.new('RGB',(32,32),'orange').save(png,format='PNG')
        wav=io.BytesIO()
        with wave.open(wav,'wb') as f:f.setnchannels(1);f.setsampwidth(2);f.setframerate(8000);f.writeframes(b'\0\0'*8000)
        calls=[]; owner=self
        class Handler(BaseHTTPRequestHandler):
            def log_message(self,*args): pass
            def reply(self,body,ctype='application/json',code=200):
                self.send_response(code);self.send_header('Content-Type',ctype);self.end_headers();self.wfile.write(body)
            def do_POST(self):
                body=self.rfile.read(int(self.headers['Content-Length']));calls.append(('POST',self.path))
                owner.assertEqual(self.headers.get('Authorization'),'Bearer test-secret')
                if self.path.endswith('/images/generations'):
                    owner.assertEqual(json.loads(body)['model'],'test-model')
                    self.reply(json.dumps({'data':[{'url':f'http://127.0.0.1:{self.server.server_port}/cdn/image.png'}]}).encode())
                elif self.path.endswith('/audio/speech'):
                    owner.assertEqual(json.loads(body)['response_format'],'wav');self.reply(wav.getvalue(),'audio/wav')
                elif self.path.endswith('/videos'):
                    owner.assertIn(b'name="input_reference"',body);self.reply(b'{"id":"v_test","status":"completed"}')
                else:self.reply(b'{}',code=404)
            def do_GET(self):
                calls.append(('GET',self.path))
                if self.path.startswith('/cdn/'):
                    owner.assertIsNone(self.headers.get('Authorization'));self.reply(png.getvalue(),'image/png')
                elif self.path.endswith('/content'):
                    owner.assertEqual(self.headers.get('Authorization'),'Bearer test-secret');self.reply(b'fixture-video','video/mp4')
                else:self.reply(b'{}',code=404)
        server=ThreadingHTTPServer(('127.0.0.1',0),Handler);thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
        try:
            cfg={'url':f'http://127.0.0.1:{server.server_port}/v1','model':'test-model','key':'test-secret','voice':'test-voice'}
            with tempfile.TemporaryDirectory() as d:
                p=Path(d);api_image('storyboard',p/'image.png',cfg);api_voice('Xin chào',p/'voice.wav',cfg)
                api_video('gentle movement',p/'image.png',p/'video.mp4',cfg,'16:9',lambda _:None)
                self.assertEqual((p/'video.mp4').read_bytes(),b'fixture-video');self.assertGreater((p/'voice.wav').stat().st_size,100)
            self.assertEqual(len(calls),5)
        finally: server.shutdown();server.server_close();thread.join()


if __name__=='__main__':unittest.main()
