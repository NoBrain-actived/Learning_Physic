"""Explicit local inference smoke test. No remote API requests and no iContent writes."""
import json
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'story_worker'))
from worker import dispatch
from core import ROOT, write

problem='Một tàu chở hàng đang di chuyển trên biển theo đường thẳng với vận tốc ban đầu 18 km/h. Khi đi vào vùng biển rộng, thuyền trưởng ra lệnh tăng công suất động cơ để tàu tăng tốc đều. Sau 100 giây, vận tốc của tàu đạt 36 km/h. Giả sử tàu chuyển động nhanh dần đều, không chịu ảnh hưởng của sóng biển và dòng hải lưu.'
def progress(message): print(message,flush=True)
if __name__=='__main__':
    p=dispatch({'action':'plan','problem':problem,'aspect':'16:9','quality':'preview'},progress)
    evidence=ROOT/'.lab-runtime/story-local-qa.json'; write(evidence,{'projectId':p['id'],'stage':'planned'})
    print('PROJECT',p['id'],flush=True)
    if '--plan-only' not in sys.argv:
        p=dispatch({'action':'generate','projectId':p['id'],'stage':'all'},progress)
        clips=[{'projectId':p['id'],'file':p['assets'][s['id']]['video']['file']} for s in p['story']['scenes']]
        p=dispatch({'action':'merge','projectId':p['id'],'items':clips},progress)
        write(evidence,{'projectId':p['id'],'export':p['exports'][0]})
        print(json.dumps(p['exports'][0],ensure_ascii=False),flush=True)
