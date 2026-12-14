"""Run the signed companion tests and derive failure from instrumentation status."""
import argparse,json,re,subprocess,sys
from pathlib import Path
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--adb',required=True)
parser.add_argument('--output',type=Path,required=True)
args=parser.parse_args()
command=[args.adb,'shell','am','instrument','-w','-r','dev.flint.test/android.test.InstrumentationTestRunner']
result=subprocess.run(command,capture_output=True,text=True,encoding='utf8',errors='replace',timeout=90)
passed=result.returncode==0 and re.search(r'OK \(5 tests\)',result.stdout) is not None and 'INSTRUMENTATION_STATUS_CODE: -2' not in result.stdout and 'FAILURES' not in result.stdout
record={'schema':1,'result':'PASS' if passed else 'FAIL','command':command,'adb_exit_code':result.returncode,'expected_tests':5,'device_environment':'Samsung SM-S938B Android 17/API37 arm64-v8a, USB','synthetic_fixtures_only':True,'instrumentation_success':passed}
args.output.parent.mkdir(parents=True,exist_ok=True);args.output.write_text(json.dumps(record,indent=2)+'\n')
print(json.dumps(record))
if not passed:
    # Tests use owned fixtures only; keep bounded error context, no logcat/profile.
    print(result.stdout[-4000:]);print(result.stderr[-1000:])
sys.exit(0 if passed else 1)
