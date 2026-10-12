from pathlib import Path
import json,os,stat,subprocess,sys
task=Path('/home/scr/flint-audio-0.2.9-20261012')
bundle=task/'bundle'
action=sys.argv[1]
assert action in {'dry-run','activate','extras'}
fd=os.open('/var/www/html',os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW)
before=os.fstat(fd)
assert (before.st_uid,before.st_gid,stat.S_IMODE(before.st_mode))==(1000,1001,0o755)
try:
 os.fchown(fd,0,before.st_gid)
 assert os.stat('/var/www/html').st_ino==before.st_ino
 if action=='extras':command=['python3',str(bundle/'activate-extras.py')]
 else:
  command=['python3','/opt/orbitchat-native-tools/0.1.14-94ca001/activate-native-feed.py','--bundle',str(bundle),'--feed-dir','/var/www/html/orbitchat-native','--public-trust','/opt/orbitchat-native-tools/0.1.14-94ca001/public-trust.json','--verifier','/opt/orbitchat-native-tools/0.1.14-94ca001/orbitchat-release','--expected-current-sha256','50d9636c6f0f00f9e3a74109d592ba5d56acfd12ce37440dbd72347814e9cfb6']
  if action=='activate':command.append('--activate')
 completed=subprocess.run(command)
finally:
 os.fchown(fd,before.st_uid,before.st_gid);os.close(fd)
after=os.stat('/var/www/html')
assert (after.st_uid,after.st_gid,stat.S_IMODE(after.st_mode),after.st_ino)==(before.st_uid,before.st_gid,stat.S_IMODE(before.st_mode),before.st_ino)
print(json.dumps({'web_parent_restored':True,'action':action,'exit_code':completed.returncode}))
sys.exit(completed.returncode)
