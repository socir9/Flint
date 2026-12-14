from pathlib import Path
import subprocess,json
root=Path('/home/scr/flint-updater-restart-20261012')
cmd=['docker','run','--rm','--network','none','--name','flint-updater-restart-verify','--label','orbitchat.task=updater-restart-20261012','-e','DISABLE_TELEMETRY=1','-e','ORBI_BUILD_ROOT=/source','-e','ORBI_EVIDENCE_DIR=/source/evidence','-v',str(root/'source')+':/source','-v',str(root/'record.py')+':/record.py:ro','-v',str(root/'verify-package.py')+':/verify-package.py:ro','-v','/var/www/html/orbitchat-native/arch/0.2.9:/old-package:ro','flint-release:0.2.5','python','/record.py','linux-package-verify','python','/verify-package.py']
subprocess.run(cmd,check=True)
