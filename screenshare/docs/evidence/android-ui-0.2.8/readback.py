from pathlib import Path
import hashlib,json,datetime
task=Path('/home/scr/flint-android-0.2.8-ui-20261012')
feed=Path('/var/www/html/orbitchat-native')
cfg=json.loads((task/'publication-config.json').read_bytes())
android=feed/'android'
active=(android/'mobile-update-manifest.json').read_bytes();m=json.loads(active)
assert m['version']=='0.2.8' and m['version_code']==20208 and m['package']=='dev.flint'
assert m['apk_signer_sha256']=='5ab606000aa886bd4f580c0fd7f6eff53ca456d60bd77fabbbc704d542c2646e'
rows=[]
for name,v in cfg['files'].items():
 p=android/'releases/0.2.8'/name;s=p.stat();sha=hashlib.file_digest(p.open('rb'),'sha256').hexdigest()
 assert s.st_size==v['bytes'] and sha==v['sha256'] and (s.st_uid,s.st_gid)==(0,0)
 rows.append({'path':str(p),'bytes':s.st_size,'sha256':sha})
assert active==(android/'releases/0.2.8/mobile-update-manifest.json').read_bytes()
assert hashlib.sha256((android/'releases/0.2.7/mobile-update-manifest.json').read_bytes()).hexdigest()==cfg['android_before_sha256']
assert hashlib.sha256((feed/'native-update-manifest.json').read_bytes()).hexdigest()==cfg['native_before_sha256']
assert json.loads((android/'releases/0.2.8/SOURCE.json').read_bytes())['source_commit']==cfg['source_commit']
v={'date_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'result':'PASS','exit_code':0,'release':'0.2.8','version_code':20208,'source_commit':cfg['source_commit'],'files':rows,'previous_0.2.7_retained':True,'native_feed_unchanged':True,'manifest_sha256':hashlib.sha256(active).hexdigest()}
(task/'publication-readback.json').write_text(json.dumps(v,indent=2))
print(json.dumps({'release':'0.2.8','version_code':20208,'source_commit':cfg['source_commit'],'matched_server_files':len(rows),'native_feed_unchanged':True,'exit_code':0}))
