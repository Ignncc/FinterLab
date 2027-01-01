"""Compare model registrations against 26.4.1 definitions without launching Horizon.

Run python3 tools/verify_catalog.py /path/to/26.4.1-summary after gen_catalog.py.
This checks file identifiers and rotations. It cannot verify renderer output.
"""
from pathlib import Path
import json,itertools,collections,sys
root=Path(sys.argv[1])
def read(p):return json.loads((root/p).read_text())
blocks=read('blocks/data.json')
defs=read('assets/block_definition/data.json')
assert read('version.json')['data_version']==5141
index={}
for line in Path('finterlab/src/model_index.rs').read_text().splitlines()[2:-1]:
    path,*mask=line.split()
    index['minecraft:block/'+path]=int(mask[0],16) if mask else 0
silhouettes=set(Path('finterlab/src/silhouette.rs').read_text().split('let ids="')[1].split('";')[0].split())
def condition(where,state):
    for k,v in where.items():
        if k=='OR':ok=any(condition(cond,state) for cond in v)
        elif k=='AND':ok=all(condition(cond,state) for cond in v)
        else:ok=(state.get(k) in v.lstrip('!').split('|'))!=v.startswith('!')
        if not ok:return False
    return True
def choose(opts):
    if type(opts) is dict:return opts
    seed=42%sum(o.get("weight",1) for o in opts)
    for o in opts:
        seed-=o.get('weight',1)
        if seed<0:return o
def route(part):
    path=part['model']
    if path not in index:return False
    if part.get("uvlock"):
        t=part.get('x',0)//90*4+part.get('y',0)//90
        assert not t or index[path]&(1<<t),path
    return True
summary=collections.Counter()
allfallback=set()
for name,(props,_) in blocks.items():
    if name in ['air','void_air','cave_air']: continue
    defn=defs[name]
    rules=[(dict(item.split('=') for item in key.split(',') if item),part) for key,part in defn.get('variants',{}).items()]
    rules += [(item.get('when',{}),item['apply']) for item in defn.get('multipart',[])]
    for values in itertools.product(*props.values()):
        state=dict(zip(props,values))
        pieces=[choose(options) for cond,options in rules if condition(cond,state)]
        wall=name.endswith('_wall') and state.get('up')=='false' and all(
            state.get(d)=='none' for d in ['north','south','east','west'])
        crop=name=='pitcher_crop' and state.get('half')=='upper' and state.get('age') in ['0','1','2']
        if wall or crop:
            assert not pieces or not all(route(part) for part in pieces), (name,state)
            summary['empty_variants']+=1
            allfallback.add(name)
        elif name in silhouettes:
            summary['special']+=1
        elif pieces and all(route(part) for part in pieces):
            summary['model']+=1
        else:
            summary['fallback']+=1
            allfallback.add(name)
assert len(blocks) - 3 == 1308 and sum(summary.values()) == 37837
assert sum(mask.bit_count() for mask in index.values()) == 2651
assert summary == {'model':36453, 'special':1307, 'empty_variants':77},summary
assert all(k.endswith('_wall') or k=='pitcher_crop' for k in allfallback)
assert len(silhouettes)==93 and len(index)==2604
print(summary, len(allfallback), 'types with empty variants',len(index),'registered models',sum(m.bit_count() for m in index.values()),'rotated forms')
print('Pack definition bytes (unminified summary)',sum(len(json.dumps(b,indent=2)) for b in defs.values()))
