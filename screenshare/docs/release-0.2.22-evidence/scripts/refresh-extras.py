from pathlib import Path
import hashlib,json
bundle=Path('screenshare/artifacts/release-0.2.22/publication-bundle')
configuration=json.loads((bundle/'extras-config.json').read_bytes())
configuration['expected_mobile']='0102258896d08b2a1ef8fd8eaf259ee67c7b7992d05848357c45f7ba2da11a89'
for name,value in configuration['files'].items():
    path=bundle/'extras'/name;value['bytes']=path.stat().st_size;value['sha256']=hashlib.sha256(path.read_bytes()).hexdigest()
(bundle/'extras-config.json').write_text(json.dumps(configuration,indent=2)+'\n')
