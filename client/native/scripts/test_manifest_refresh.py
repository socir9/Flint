import copy,hashlib,importlib.util,json,subprocess,sys,tempfile,unittest
from pathlib import Path
spec=importlib.util.spec_from_file_location('refresh',Path(__file__).with_name('refresh-native-manifest.py'));refresh=importlib.util.module_from_spec(spec);spec.loader.exec_module(refresh)
class RefreshTests(unittest.TestCase):
 def example(self):return {'keyId':'fixture','payload':{'releaseVersion':'0.1.1','artifacts':{'windows-zip':{'url':'https://ghostdrive.zapto.org/native/releases/0.1.1/owned.zip','sha256':'a'*64}},'publishedAt':'old','expiresAt':'old'},'signature':'public test envelope'}
 def test_refresh_can_only_change_signed_times_and_signature(self):
  old=self.example();new=copy.deepcopy(old);new['payload'].update(publishedAt='new',expiresAt='new');new['signature']='new';refresh.unchanged(old,new)
  for field in ['releaseVersion','artifacts']:
   bad=copy.deepcopy(new);bad['payload'][field]='tampered'
   with self.assertRaises(RuntimeError):refresh.unchanged(old,bad)
  new['keyId']='other'
  with self.assertRaises(RuntimeError):refresh.unchanged(old,new)
 def test_publication_cas_preserves_old_current_and_objects_on_stale_writer(self):
  with tempfile.TemporaryDirectory()as directory:
   root=Path(directory);old=json.dumps(self.example()).encode();new=copy.deepcopy(self.example());new['payload'].update(publishedAt='new',expiresAt='new');data=json.dumps(new).encode()
   current=root/'native-update-manifest.json';current.write_bytes(old);artifact=root/'owned.zip';artifact.write_bytes(b'untouched')
   for expected,code in [('0'*64,1),(hashlib.sha256(old).hexdigest(),0)]:
    program=refresh.publication_program(expected,data).replace("Path('/var/www/html/orbitchat-native')",'Path('+repr(str(root))+')')
    # Already inside the owned Linux guest: exercise actual flock/CAS directly.
    # Windows retains its explicit private Linux fixture, never a host writer.
    script=root/'writer.py';script.write_text(program,encoding='utf-8')
    command=([sys.executable,'-c',program] if sys.platform.startswith('linux') else
             ['docker','run','--rm','--network','none','--mount',f'type=bind,source={root},target=/owned',
              'orbitchat-slint-arch','python','-c',program.replace(repr(str(root)),repr('/owned'))])
    result=subprocess.run(command,capture_output=True,text=True)
    self.assertEqual(result.returncode,code,result.stderr)
    self.assertEqual(current.read_bytes(),old if code else data)
    self.assertEqual(artifact.read_bytes(),b'untouched')
if __name__=='__main__':unittest.main()
