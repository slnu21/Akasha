"""Akasha 스키마 검증: (1) 스키마 자체 유효성 (2) 예시 통과 (3) 일부러 틀린 사례는 거부되는지."""
import copy, io, json, sys
from pathlib import Path
from jsonschema import Draft202012Validator
from referencing import Registry, Resource

root = Path(sys.argv[1])
schemas = {p.name: json.load(io.open(p, encoding='utf-8')) for p in root.glob('*.schema.json')}
reg = Registry().with_resources([(s['$id'], Resource.from_contents(s)) for s in schemas.values()])
V = {}
for name, s in schemas.items():
    Draft202012Validator.check_schema(s)
    V[name.split('.')[0]] = Draft202012Validator(s, registry=reg)
print('schemas ok:', sorted(V))

fail = 0
def check(kind, obj, expect_ok, label):
    global fail
    errs = list(V[kind].iter_errors(obj))
    ok = not errs
    status = 'PASS' if ok == expect_ok else 'FAIL'
    if status == 'FAIL':
        fail += 1
    print(f'{status} {label} (valid={ok})' + ('' if ok else ' :: ' + errs[0].message[:110]))

ex = root / 'examples'
for kind in ['rule', 'project', 'conflict', 'decision', 'exemplar']:
    for p in sorted((ex / (kind + 's')).glob('*.json')):
        check(kind, json.load(io.open(p, encoding='utf-8')), True, f'{kind}/{p.name}')
check('config', json.load(io.open(ex / 'akasha.json', encoding='utf-8')), True, 'config/akasha.json')
for i, line in enumerate(io.open(ex / 'events.jsonl', encoding='utf-8')):
    check('event', json.loads(line), True, f'event line {i + 1}')

# 거부돼야 하는 사례
r = json.load(io.open(ex / 'rules' / 'R-GIT-001.json', encoding='utf-8'))
bad = copy.deepcopy(r); bad['approved']['by'] = 'agent:x'
check('rule', bad, False, 'global rule approved by agent')
bad = copy.deepcopy(r); del bad['approved']
check('rule', bad, False, 'global rule without approval')
bad = copy.deepcopy(r); bad['status'] = 'project'
check('rule', bad, False, 'project rule without scope.projects')
bad = copy.deepcopy(r); bad['id'] = 'R-ui-1'
check('rule', bad, False, 'malformed rule id')
bad = copy.deepcopy(r); bad['evidence'] = [{'ref': 'mem:no-slash'}]
check('rule', bad, False, 'malformed memory ref')
bad = copy.deepcopy(r); bad['scope'] = {}
check('rule', bad, False, 'rule without scope text')
c = json.load(io.open(ex / 'conflicts' / 'C-01.json', encoding='utf-8'))
bad = copy.deepcopy(c); del bad['resolution']
check('conflict', bad, False, 'resolved conflict without resolution')
bad = copy.deepcopy(c); bad['members'] = bad['members'][:1]
check('conflict', bad, False, 'conflict with one member')
bad = copy.deepcopy(c); bad['resolution']['by'] = 'agent'
check('conflict', bad, False, 'conflict resolved by agent')
pj = json.load(io.open(ex / 'projects' / 'p-md-reader.json', encoding='utf-8'))
bad = copy.deepcopy(pj); bad['rating']['by'] = 'scan'
check('project', bad, False, 'rating written by scanner')
bad = copy.deepcopy(pj); bad['scan']['extra'] = 1
check('project', bad, False, 'unknown scan field')
print('FAILURES:', fail)
sys.exit(1 if fail else 0)
