from pathlib import Path
import datetime,hashlib,json,urllib.request
task=Path(__file__).resolve().parent
published=json.loads((task/'publication.json').read_bytes())
for name,expected in published['files'].items():
 h=hashlib.sha256();size=0
 with urllib.request.urlopen(published['url']+name,timeout=60) as response:
  while data:=response.read(1024*1024):h.update(data);size+=len(data)
 assert {'sha256':h.hexdigest(),'bytes':size}==expected,name
result={'result':'PASS','files_matched':len(published['files']),'url':published['url'],'at':datetime.datetime.now(datetime.timezone.utc).isoformat()}
(task/'public-readback.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result))
