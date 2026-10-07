"""Exercise the complete extracted Rust package with the SDK removed from PATH."""
from pathlib import Path
import importlib.util,json,os,shutil,subprocess,tempfile,zipfile,hashlib,sys,re
root=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('pe_imports',root/'scripts/pe-imports.py');pe=importlib.util.module_from_spec(spec);spec.loader.exec_module(pe)
distribution=root/'artifacts/distribution/windows'
checksum,name=(distribution/'SHA256SUMS.txt').read_text().strip().split(maxsplit=1)
assert re.fullmatch(r'[a-f0-9]{64}',checksum) and re.fullmatch(r'OrbitChat-Rust-[0-9A-Za-z.+-]+-native-runtime-windows-x86_64\.zip',name),'Invalid package producer receipt'
archive_path=distribution/name
assert hashlib.sha256(archive_path.read_bytes()).hexdigest()==checksum,'Current producer bytes differ'
with zipfile.ZipFile(archive_path) as archive:
    assert archive.testzip() is None,'Corrupt package'
    names=set(archive.namelist());assert {'orbitchat.exe','orbitchat-update.exe','native-install.json','licenses/inventory.json','media-inventory.json','licenses/libwebrtc-native/LICENSE.md'}<=names
    assert not any(name.endswith(('.js','.mjs','.pyd','.py')) for name in names)
    with tempfile.TemporaryDirectory(prefix='orbitchat-portable-test-') as directory:
        scratch=Path(directory).resolve()
        assert scratch.parent==Path(tempfile.gettempdir()).resolve()
        destination=scratch/'install';destination.mkdir()
        run=scratch/'run';run.mkdir()
        for name in names:
            assert not Path(name).is_absolute() and '..' not in Path(name).parts
        archive.extractall(destination)
        packaged={path.name.lower() for path in destination.rglob('*.dll')}
        for binary in [*destination.glob('*.exe'),*destination.rglob('*.dll')]:
            for dependency in pe.imports(binary):
                assert dependency in packaged or dependency.startswith(('api-ms-','ext-ms-')) or (Path(os.environ['SystemRoot'])/'System32'/dependency).is_file(),f'Unbundled dependency: {dependency}'
        environment=os.environ.copy()
        for name in list(environment):
            if name.startswith(('GST_','SYSTEM_DEPS_','ORBITCHAT_','SLINT_')):environment.pop(name)
        environment.update(DISABLE_TELEMETRY='1',PATH=str(destination)+os.pathsep+str(Path(os.environ['SystemRoot'])/'System32'),GST_REGISTRY=str(run/'test-registry.bin'),GST_PLUGIN_SYSTEM_PATH_1_0=str(destination/'lib/gstreamer-1.0'))
        for action in ['--build-info','--verify-ui','--verify-ux','--verify-fonts','--verify-tray','--verify-notifications','--verify-updater','--verify-media']:
            # GUI-subsystem binaries need explicit pipes for diagnostics when
            # the parent has no console. Keep actual nonzero exits authoritative.
            result=subprocess.run([str(destination/'orbitchat.exe'),action],cwd=run,env=environment,capture_output=True,text=True,encoding="utf-8",errors="replace")
            print(result.stdout,end='')
            print(result.stderr,end='',file=sys.stderr)
            result.check_returncode()
        marker=json.loads((destination/'native-install.json').read_text())
        assert marker['runtime']=='Rust' and marker['name']=='OrbitChat'
        assert {item['path'] for item in marker['files']} == {p.relative_to(destination).as_posix() for p in destination.rglob('*') if p.is_file() and p.name!='native-install.json'}
        for item in marker['files']:
            file=destination/item['path'];assert file.stat().st_size==item['size'] and hashlib.sha256(file.read_bytes()).hexdigest()==item['sha256']
        standalone=scratch/'standalone-helper';standalone.mkdir()
        for name in ['orbitchat-update.exe','vcruntime140.dll','vcruntime140_1.dll','msvcp140.dll']:
            source=destination/name
            if source.is_file():shutil.copy2(source,standalone/name)
        helper_environment={**environment,'PATH':str(standalone)+os.pathsep+str(Path(os.environ['SystemRoot'])/'System32')}
        info=json.loads(subprocess.check_output([str(standalone/'orbitchat-update.exe'),'--build-info'],cwd=run,env=helper_environment,text=True))
        assert info['runtime']=='Rust' and info['javascript_runtime'] is False
        summary={'source':'local-process','platform':'windows','complete_package':True,'dll_count':len(packaged),'checks':['PE normal/delay imports','no JS/Python runtime','extracted build-info','extracted headless UI','extracted keyboard/avatar regressions','extracted Latin/emoji/CJK glyph pixels','extracted desktop controls without host shell','extracted notification/session gates without OS backend','Slint updater controls and standalone Rust helper','complete managed installation hashes','extracted synthetic Opus/video playback and PCM meter'],'exit_code':0}
        (root/'artifacts/portable-verification.json').write_text(json.dumps(summary,indent=2),encoding='utf-8')
print('PASS: complete portable Rust package, actual native UI and media without the development SDK')
