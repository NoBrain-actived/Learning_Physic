"""Pilot: existing text API -> iContent local FLUX -> illustrated HyperFrames video.

Run with iContent's .venv Python. Models are reused in place, never downloaded.
"""
from __future__ import annotations
import argparse
import base64
import html
import json
import os
from pathlib import Path
import sys
import subprocess
import time
import textwrap
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
PLANNER = """You are a Vietnamese science teacher and art director. Create a coherent 3-shot storyboard for a 2D illustrated teaching video based on the user's problem. Return only a JSON object:
{"title":"Vietnamese title","summary":"Vietnamese explanation with checked numeric answers","warnings":["limitations"],"scenes":[{"caption":"Vietnamese stage heading, <=65 characters","detail":"Vietnamese key fact, <=110 characters","imagePrompt":"English art direction, 100-160 words"}]}
Exactly 3 scenes: initial situation, evolution, final explanation. Work out the physics accurately, converting km/h to m/s. Do not invent a question when absent. For the supplied accelerating ship, initial 5m/s, final 10m/s after 100s, acceleration .05m/s2, distance 750m, at60s velocity8m/s, time to30km/h=66.6667s.
Each imagePrompt must describe a polished side-view 2D editorial illustration, consistent recognizable subject and palette, with useful scene detail and generous negative space. For a cargo ship: deep navy hull with shaped bow/stern, multi-colored shipping containers, bridge windows, mast, funnel, layered turquoise sea and a visible waterline, refined clean vector-like shapes, soft lighting, natural proportions. The same ship faces right in all 3 frames. Calm flat sea, no storm or pitching because the problem excludes waves/current. Avoid simplistic icons, paper boats and abstract rectangles standing for the subject. Scene changes may be subtle; prioritize subject consistency. Do not draw text, numbers, labels, formulas, speed lines or diagrams in the image; typography and quantitative overlays will be added by code. Use English image prompts and Vietnamese educational text. Do not claim the images are a physically exact simulation. Do not infer that water drag or wind resistance is zero just because waves/currents are excluded; the given acceleration is the net acceleration."""

def load_settings():
    settings = {}
    env_file = ROOT / '.env'
    if env_file.exists():
        for line in env_file.read_text(encoding='utf-8-sig').splitlines():
            if '=' in line and not line.lstrip().startswith('#'):
                key, value = line.split('=', 1)
                settings[key.strip()] = value.strip().strip('\"\'')
    for key in ('AI_API_KEY','AI_BASE_URL','AI_MODEL','AI_TIMEOUT_SECONDS'):
        if key in os.environ:
            settings[key] = os.environ[key]
    return settings

def plan(problem: str):
    cfg = load_settings()
    if not cfg.get('AI_API_KEY'):
        raise RuntimeError('Configure AI_API_KEY in .env first')
    payload = {'model':cfg.get('AI_MODEL','deepseek-v4-pro'), 'messages':[{'role':'system','content':PLANNER},{'role':'user','content':problem}], 'response_format':{'type':'json_object'}, 'max_tokens':2800}
    if 'deepseek' in payload['model'].lower():
        payload['thinking'] = {'type':'disabled'}
    req = urllib.request.Request(cfg['AI_BASE_URL'].rstrip('/')+'/chat/completions', data=json.dumps(payload).encode(), headers={'Authorization':'Bearer '+cfg['AI_API_KEY'],'Content-Type':'application/json'})
    with urllib.request.urlopen(req,timeout=min(600,int(cfg.get('AI_TIMEOUT_SECONDS',180)))) as response:
        raw=json.load(response)
    content=raw['choices'][0]['message']['content'].strip().removeprefix('```json').removesuffix('```').strip()
    result=json.loads(content)
    if len(result.get('scenes',[])) != 3:
        raise ValueError('Planner must return exactly 3 scenes')
    for scene in result['scenes']:
        if not all(isinstance(scene.get(k),str) and scene[k].strip() for k in ('caption','detail','imagePrompt')):
            raise ValueError('Incomplete storyboard scene')
    return result

def compose(board, out: Path):
    # Typography and timing are deterministic; image generation does not draw equations.
    esc=lambda s: html.escape(str(s),quote=True)
    groups=[]
    for i,scene in enumerate(board['scenes']):
        encoded=base64.b64encode((out/'assets'/f'scene-{i+1}.png').read_bytes()).decode()
        detail=''.join(f'<text x="64" y="{645+n*29}" fill="#f4f8ff" font-size="24" font-family="Arial">{esc(line)}</text>' for n,line in enumerate(textwrap.wrap(scene['detail'],width=88)[:2]))
        groups.append(f'''<g id="shot{i}" opacity="{1 if i==0 else 0}"><g id="art{i}"><image x="0" y="0" width="1280" height="720" preserveAspectRatio="xMidYMid meet" href="data:image/png;base64,{encoded}"/></g><rect y="0" width="1280" height="115" fill="#091d31"/><text x="64" y="48" fill="#80ded7" font-size="20" font-family="Arial">CẢNH {i+1} / 3 · MINH HỌA BẰNG AI LOCAL</text><text x="64" y="91" fill="#f4f8ff" font-size="32" font-family="Arial" font-weight="700">{esc(scene['caption'])}</text><rect y="614" width="1280" height="106" fill="#091d31"/>{detail}<text x="64" y="705" fill="#9db7cb" font-size="18" font-family="Arial">Ảnh minh họa theo storyboard · không phải mô phỏng động học liên tục</text></g>''')
    animations=[]
    for i in range(3):
        start=i*6
        if i:
            animations.append(f"tl.fromTo('#shot{i}',{{opacity:0}},{{opacity:1,duration:.7,ease:'none'}},{start});")
        animations.append(f"tl.fromTo('#art{i}',{{scale:1}},{{scale:1.035,duration:6,ease:'none',svgOrigin:'640 370'}},{start});")
    animations.append("tl.to({}, {duration:.001},17.999);")
    gsap=(ROOT/'render/node_modules/gsap/dist/gsap.min.js').read_text(encoding='utf-8')
    (out/'assets'/'gsap.min.js').write_text(gsap,encoding='utf-8')
    document='''<!doctype html><html lang="vi"><head><meta charset="UTF-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; script-src 'self' 'unsafe-inline'; style-src 'unsafe-inline'; font-src data:; connect-src 'none'; base-uri 'none'; form-action 'none'"><style>html,body{margin:0;width:1280px;height:720px;overflow:hidden;background:#091d31}svg{width:1280px;height:720px;display:block}</style></head><body><div id="main" data-composition-id="main" data-start="0" data-duration="18" data-width="1280" data-height="720"><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 720"><rect width="1280" height="720" fill="#091d31"/>'''+''.join(groups)+'''</svg></div><script src="assets/gsap.min.js"></script><script>const tl=gsap.timeline({paused:true});\n'''+''.join(animations)+'''\nwindow.__timelines={main:tl};</script></body></html>'''
    (out/'index.html').write_text(document,encoding='utf-8')
    from PIL import Image, ImageDraw, ImageFont
    sheet=Image.new('RGB',(1152,280),'#091d31')
    pen=ImageDraw.Draw(sheet)
    font=ImageFont.truetype('C:/Windows/Fonts/arial.ttf',17) if os.name=='nt' else ImageFont.load_default()
    for i,scene in enumerate(board['scenes']):
        with Image.open(out/'assets'/f'scene-{i+1}.png') as image:
            sheet.paste(image.convert('RGB').resize((384,216)),(i*384,0))
        for n,line in enumerate(textwrap.wrap(f"{i+1}. {scene['caption']}",width=38)[:2]):
            pen.text((i*384+12,228+n*22),line,font=font,fill='#f4f8ff')
    sheet.save(out/'storyboard.png')

def draw_low_memory(source: Path, prompt: str, refs: list[Path], target: Path, width: int, height: int):
    prompt_file=target.with_suffix('.prompt.txt')
    prompt_file.write_text(prompt,encoding='utf-8')
    ai=source/'ai'
    engine=ai/'engines/sd-fc350be/sd-cli.exe'
    cmd=[str(engine),'--diffusion-model',str(ai/'models/flux-2-klein-4b-Q4_0.gguf'),'--llm',str(ai/'models/Qwen3-4B-Q4_K_M.gguf'),'--vae',str(ai/'models/flux2-vae.safetensors'),'--prompt-file',str(prompt_file),'--cfg-scale','1.0','--steps','4','--sampling-method','euler','-W',str(width),'-H',str(height),'-o',str(target),'-s','2468','--backend','te=cpu,vae=cpu,diffusion=vulkan0','--max-vram','1.8','--flash-attn','on']
    for reference in refs:
        cmd.extend(['-r',str(reference)])
    with target.with_suffix('.log').open('w',encoding='utf-8') as log:
        result=subprocess.run(cmd,cwd=engine.parent,stdout=log,stderr=subprocess.STDOUT,timeout=1200,creationflags=subprocess.CREATE_NO_WINDOW if os.name=='nt' else 0)
    if result.returncode or not target.exists():
        raise RuntimeError(f'Local image engine failed ({result.returncode}); see {target.with_suffix(".log")}')
    return target.read_bytes()

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('--icontent-root',default=os.environ.get('ICONTENT_ROOT',r'D:\Youtube\Tools\iContent-0.6.1\iContent'))
    parser.add_argument('--problem-file',required=True)
    parser.add_argument('--output',default='video-jobs/local-storyboard-pilot')
    parser.add_argument('--width',type=int,default=768)
    parser.add_argument('--height',type=int,default=432)
    args=parser.parse_args()
    out=(ROOT/args.output).resolve()
    if not out.is_relative_to(ROOT/'video-jobs'):
        raise ValueError('Output must be inside video-jobs')
    out.mkdir(parents=True,exist_ok=True);(out/'assets').mkdir(exist_ok=True)
    source=Path(args.icontent_root).resolve()
    os.environ['ICONTENT_AI_DIR']=str(source/'ai')
    sys.path.insert(0,str(source))
    from icontent.localai import image_ready
    if not image_ready():
        raise RuntimeError('iContent FLUX local package is incomplete')
    board_file=out/'storyboard.json'
    if board_file.exists():
        board=json.loads(board_file.read_text(encoding='utf-8'))
    else:
        print('Planning storyboard with configured text API...',flush=True)
        board=plan(Path(args.problem_file).read_text(encoding='utf-8-sig'))
        board_file.write_text(json.dumps(board,ensure_ascii=False,indent=2),encoding='utf-8')
    for i,scene in enumerate(board['scenes']):
        target=out/'assets'/f'scene-{i+1}.png'
        if target.exists():
            print(f'Reusing scene {i+1}',flush=True);continue
        print(f'FLUX local: scene {i+1}/3...',flush=True)
        refs=[out/'assets/scene-1.png'] if i else []
        prompt=scene['imagePrompt']+' No text, no typography, no numbers, no watermark. '+('Use the reference image to preserve the same cargo ship, colors, proportions, and illustration style.' if refs else '')
        start=time.monotonic()
        image=draw_low_memory(source,prompt,refs,target,args.width,args.height)
        target.write_bytes(image)
        print(f'Scene {i+1}: {time.monotonic()-start:.1f}s, {len(image)} bytes',flush=True)
    compose(board,out)
    print(f'Project ready: {out}',flush=True)
    print(f'Render: node scripts/hyperframes-render.mjs "{out}"',flush=True)

if __name__=='__main__':
    main()
