"""FFmpeg rendering with allowlisted edits; no shell/filter text supplied by the model."""
import json
import math
import shutil
import subprocess
from pathlib import Path

NO_WINDOW = getattr(subprocess, 'CREATE_NO_WINDOW', 0)


def run(args, log, timeout=1800):
    with open(log, 'ab') as out:
        subprocess.run([str(x) for x in args], stdout=out, stderr=out, stdin=subprocess.DEVNULL,
                       check=True, timeout=timeout, creationflags=NO_WINDOW)


def probe(path):
    result = subprocess.run([shutil.which('ffprobe') or 'ffprobe', '-v','error','-show_format','-show_streams','-of','json',str(path)],
                            capture_output=True, timeout=25, creationflags=NO_WINDOW)
    if result.returncode:
        raise ValueError('Không đọc được media. Chỉ dùng video/ảnh/âm thanh hợp lệ.')
    p = json.loads(result.stdout)
    streams = p.get('streams', [])
    video = next((s for s in streams if s['codec_type']=='video'), {})
    return {'duration': float(p.get('format',{}).get('duration',0)), 'width':video.get('width',0), 'height':video.get('height',0),
            'audio':any(s['codec_type']=='audio' for s in streams)}


def canvas(aspect, quality='preview'):
    w,h = {'16:9':(1280,720),'9:16':(720,1280),'1:1':(960,960)}.get(aspect,(1280,720))
    if quality == 'preview': w,h = (max(256,round(x*.6/16)*16) for x in (w,h))
    return w,h


def caption(path, speaker, dialogue, w, h):
    from PIL import Image, ImageDraw, ImageFont
    image = Image.new('RGBA',(w,h)); draw = ImageDraw.Draw(image)
    font_path = Path('C:/Windows/Fonts/segoeui.ttf')
    font = ImageFont.truetype(str(font_path), max(15,round(w/37)))
    small = ImageFont.truetype(str(font_path), max(13,round(w/48)))
    words = dialogue.split(); lines = []; line = ''
    for word in words:
        new = (line+' '+word).strip()
        if draw.textlength(new,font=font) > w*.87 and line:
            lines.append(line); line=word
        else: line=new
    if line: lines.append(line)
    lh = font.size*1.45; bh = int((len(lines)+1)*lh+30)
    draw.rounded_rectangle((w*.035,h-bh-14,w*.965,h-14),radius=14,fill=(11,10,9,228))
    y=h-bh
    draw.text((w*.065,y),speaker,fill='#ffb432',font=small); y+=lh
    for line in lines:
        draw.text((w*.065,y),line,fill='#fff6e6',font=font); y+=lh
    image.save(path)


def scene_clip(image, audio, overlay, out, seconds, aspect, quality, source_video=None):
    w,h=canvas(aspect,quality); frames=round(seconds*30)
    inputs=['-i',source_video] if source_video else ['-loop','1','-framerate','30','-i',image]
    inputs += ['-i',audio,'-loop','1','-i',overlay]
    if source_video:
        v=f'scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},fps=30,tpad=stop_mode=clone:stop_duration={seconds}'
    else:
        v=f"scale={w*2}:{h*2}:force_original_aspect_ratio=increase,crop={w*2}:{h*2},zoompan=z='min(zoom+0.00045,1.09)':x='iw/2-iw/zoom/2':y='ih/2-ih/zoom/2':d=1:s={w}x{h}:fps=30"
    audio_duration=probe(audio)['duration']
    tempo=max(1, audio_duration / max(.1,seconds-.2))
    if tempo>1.28:
        raise ValueError(f'Lời thoại dài {audio_duration:.1f}s, cảnh chỉ {seconds:g}s. Hãy rút ngắn lời hoặc tăng thời lượng cảnh.')
    graph=f'[0:v]{v},setsar=1[v];[v][2:v]overlay=0:0:shortest=1,format=yuv420p[out];[1:a]atempo={tempo:.6f},apad,atrim=duration={seconds},asetpts=PTS-STARTPTS[a]'
    tmp=out.with_name(out.stem+'-part.mp4')
    run(['ffmpeg','-y','-hide_banner','-loglevel','error',*inputs,'-filter_complex_threads','1','-filter_complex',graph,
         '-map','[out]','-map','[a]','-frames:v',frames,'-t',seconds,'-c:v','libx264','-preset','veryfast','-crf','21',
         '-c:a','aac','-b:a','160k','-ar','48000','-movflags','+faststart',tmp],out.parent/'ffmpeg.log')
    tmp.replace(out)


def motion_voice(video, audio, out, seconds):
    tempo=max(1,probe(audio)['duration']/max(.1,seconds-.2))
    if tempo>1.28:raise ValueError('Lời thoại dài hơn cảnh. Rút ngắn lời hoặc tăng thời lượng; không tự cắt lời.')
    tmp=out.with_name(out.stem+'-part.mp4')
    run(['ffmpeg','-y','-v','error','-i',video,'-i',audio,'-map','0:v:0','-map','1:a:0','-c:v','copy',
         '-af',f'atempo={tempo:.6f},apad,atrim=duration={seconds},asetpts=PTS-STARTPTS','-t',seconds,
         '-c:a','aac','-b:a','160k','-ar','48000','-movflags','+faststart',tmp],out.parent/'ffmpeg.log')
    tmp.replace(out)


TRANSITIONS = {'':'Không', 'fade':'Mờ chồng', 'fadeblack':'Tối dần','slideleft':'Trượt sang trái','wipeleft':'Quét sang trái','circleopen':'Mở tròn','dissolve':'Tan vào'}


def montage(items, out, aspect='16:9', transition='', trans_duration=.5):
    from core import validate_edit
    if not 1<=len(items)<=32 or transition not in TRANSITIONS or not isinstance(trans_duration,(int,float)) or not math.isfinite(trans_duration) or not .1<=trans_duration<=3:
        raise ValueError('Ghép tối đa 32 clip; chuyển cảnh 0,1–3 giây.')
    w,h=canvas(aspect,'final'); args=[]; graph=[]; durations=[]
    for i,item in enumerate(items):
        p=Path(item['path']); info=probe(p)
        if not info['width'] or info['duration']<=0 or info['duration']>1800:
            raise ValueError('Clip cần có hình và thời lượng 0–1800 giây.')
        edit=validate_edit(item.get('edit',{}),info['duration']); dur=(edit['end']-edit['start'])/edit['speed']; durations.append(dur)
        args+=['-i',p]
        base=f'[{i}:v]trim=start={edit["start"]}:end={edit["end"]},setpts=(PTS-STARTPTS)/{edit["speed"]},fps=30,setsar=1'
        if edit['fit']=='crop':
            graph.append(base+f',scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},format=yuv420p[v{i}]')
        elif edit['fit']=='black':
            graph.append(base+f',scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,format=yuv420p[v{i}]')
        else:
            graph.append(base+f',split=2[bg{i}][fg{i}];[bg{i}]scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},boxblur=20:2[b{i}];[fg{i}]scale={w}:{h}:force_original_aspect_ratio=decrease[f{i}];[b{i}][f{i}]overlay=(W-w)/2:(H-h)/2,format=yuv420p[v{i}]')
        if info['audio']:
            graph.append(f'[{i}:a]atrim=start={edit["start"]}:end={edit["end"]},asetpts=PTS-STARTPTS,atempo={edit["speed"]},volume={edit["volume"]},aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,apad,atrim=duration={dur}[a{i}]')
        else: graph.append(f'anullsrc=r=48000:cl=stereo,atrim=duration={dur}[a{i}]')
    n=len(items)
    overlap=min(trans_duration,min(durations)/2.01)
    if not transition or n==1:
        graph.append(''.join(f'[v{i}][a{i}]' for i in range(n))+f'concat=n={n}:v=1:a=1[vout][aout]')
        duration=sum(durations)
    else:
        vv,aa='v0','a0'; elapsed=durations[0]
        for i in range(1,n):
            graph.append(f'[{vv}][v{i}]xfade=transition={transition}:duration={overlap}:offset={elapsed-overlap}[x{i}];[{aa}][a{i}]acrossfade=d={overlap}[y{i}]')
            vv,aa=f'x{i}',f'y{i}'; elapsed+=durations[i]-overlap
        graph.append(f'[{vv}]null[vout];[{aa}]anull[aout]'); duration=elapsed
    if duration>1800: raise ValueError('Video ghép tối đa 30 phút.')
    tmp=out.with_name(out.stem+'-part.mp4')
    run(['ffmpeg','-y','-hide_banner','-loglevel','error',*args,'-filter_complex_threads','1','-filter_complex',';'.join(graph),
         '-map','[vout]','-map','[aout]','-c:v','libx264','-preset','veryfast','-crf','22','-c:a','aac','-b:a','192k','-movflags','+faststart',tmp],out.parent/'ffmpeg.log')
    tmp.replace(out)
    return probe(out)
