import hashlib,json,wave,xml.etree.ElementTree as ET
from pathlib import Path
n=Path(r'I:\orbi chat\.worktrees\chat-polish-012\client\native')
emoji=n/'assets/emoji';catalog=json.loads((emoji/'catalog.json').read_text(encoding='utf-8'))
entries=catalog['entries'];assert len(entries)==601 and len({e['glyph'] for e in entries})==601
for e in entries:
    p=emoji/e['file'];raw=p.read_bytes();assert hashlib.sha256(raw).hexdigest()==e['sha256']
    for node in ET.fromstring(raw).iter():
        assert node.tag.rsplit('}',1)[-1] not in {'script','foreignObject'}
        assert all(v.startswith('#') for k,v in node.attrib.items() if k.rsplit('}',1)[-1]=='href')
sounds=n/'assets/sounds';meta=json.loads((sounds/'incoming-call-source.json').read_text())
original=Path(r'G:\pobrane\m2-res_106p.mp4');converted=Path(r'G:\pobrane\m2-res_106p.wav')
assert hashlib.sha256(original.read_bytes()).hexdigest()==meta['source_sha256']
assert hashlib.sha256((sounds/'incoming-call.wav').read_bytes()).hexdigest()==meta['sha256']
assert converted.read_bytes()==(sounds/'incoming-call.wav').read_bytes()
with wave.open(str(converted),'rb') as f:
    assert (f.getnchannels(),f.getsampwidth(),f.getframerate(),f.getnframes())==(1,2,48000,589824)
    pcm=hashlib.sha256(f.readframes(f.getnframes())).hexdigest()
assert pcm=='4a6c9d949bb1f1d8bd920c856eee969adf66dfad64826503ab36919f8764117f'
print(json.dumps({'emoji_count':601,'artwork_sha256_verified':True,'external_SVG_resources':False,'original_video_preserved':True,'converted_copy_equals_bundled_sound':True,'ringtone_seconds':12.288,'pcm_sha256':pcm}))
