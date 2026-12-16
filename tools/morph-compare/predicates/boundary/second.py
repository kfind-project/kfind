"""1차 가림 검토와 실제 원형, 사전, 범위에 일치하는 경로를 대조한다."""
from collections import defaultdict
from pathlib import Path
import sys
from freeze import read,write
from seal import ROOT

ids=defaultdict(list)
for r in read(Path('target/compound-audit/run1/records.tsv')):
    if r['source']=='krdict' and r['pos'] in ('VV','VX','VA'):
        ids[r['lemma']].append(r['source_id']+r['pos'])
cases={r['key']:r for r in read(ROOT/'cases.tsv')}
before={r['key']:r for r in read(ROOT/'start.tsv')}
rows=[]
for r in read(Path(__file__).with_name('blind.tsv')):
    k=r['key']
    c=cases[k]
    v=before[k]
    a=c['a']+'-'+c['b']
    path=v['paths'].split(',')[v['token'].split(',').index(a)]
    rows.append((r['order'],k,c['q'],c['location'],c['hash'],a,r['first'],r['analysis'],
                 ','.join(ids[c['q']]) or '-',path))
write(ROOT/'second.tsv','order key query location hash span first analysis ids path',rows)
