import runpy,sys
import yaml
sys.path.insert(0,'/workspace/server/src')
build=runpy.run_path('/workspace/server/scripts/export_openapi.py')['build_contract']
with open('/workspace/contracts/openapi.yaml',encoding='utf-8') as stream:
    expected=yaml.safe_load(stream)
assert build()==expected, 'Exported OpenAPI differs from committed contract'
print('OpenAPI parity: PASS')
