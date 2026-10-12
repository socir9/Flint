from pathlib import Path
import hashlib,json,urllib.request,datetime
task=Path(__file__).resolve().parent
cfg=json.loads((task/'publication-config.json').read_bytes())
base='https://ghostdrive.zapto.org/native/'
def fetch(url):
    with urllib.request.urlopen(urllib.request.Request(url,headers={'Cache-Control':'no-cache'}),timeout=90) as r:return r.read()
manifest=fetch(base+'android/mobile-update-manifest.json')
assert hashlib.sha256(manifest).hexdigest()==cfg['files']['mobile-update-manifest.json']['sha256']
m=json.loads(manifest)
assert (m['version'],m['version_code'])==('0.2.8',20208)
for name,entry in cfg['files'].items():
    data=fetch(base+'android/releases/0.2.8/'+name)
    assert len(data)==entry['bytes'] and hashlib.sha256(data).hexdigest()==entry['sha256'],name
assert hashlib.sha256(fetch(base+'native-update-manifest.json')).hexdigest()==cfg['native_before_sha256']
assert hashlib.sha256(fetch(base+'android/releases/0.2.7/mobile-update-manifest.json')).hexdigest()==cfg['android_before_sha256']
result={'result':'PASS','version':'0.2.8','version_code':20208,'files_matched':len(cfg['files']),'native_feed_unchanged':True,'previous_0.2.7_retained':True,'apk_sha256':m['sha256'],'date_utc':datetime.datetime.now(datetime.timezone.utc).isoformat()}
(task/'public-readback.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps(result))
