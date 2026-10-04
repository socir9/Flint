"""Exercise the complete extracted Rust package with the SDK removed from PATH."""
from pathlib import Path
import importlib.util,json,os,subprocess,tempfile,zipfile
root=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('pe_imports',root/'scripts/pe-imports.py');pe=importlib.util.module_from_spec(spec);spec.loader.exec_module(pe)
archive_path=root/'artifacts/distribution/windows/OrbitChat-Rust-0.1.0-native-runtime-windows-x86_64.zip'
with zipfile.ZipFile(archive_path) as archive:
    assert archive.testzip() is None,'Corrupt package'
    names=set(archive.namelist());assert {'orbitchat.exe','licenses/inventory.json','media-inventory.json','licenses/libwebrtc-native/LICENSE.md'}<=names
    assert not any(name.endswith(('.js','.mjs','.pyd','.py')) for name in names)
    with tempfile.TemporaryDirectory(prefix='orbitchat-portable-test-') as directory:
        destination=Path(directory).resolve()
        assert destination.parent==Path(tempfile.gettempdir()).resolve()
        for name in names:
            assert not Path(name).is_absolute() and '..' not in Path(name).parts
        archive.extractall(destination)
        packaged={path.name.lower() for path in destination.rglob('*.dll')}
        for binary in [destination/'orbitchat.exe',*destination.rglob('*.dll')]:
            for dependency in pe.imports(binary):
                assert dependency in packaged or dependency.startswith(('api-ms-','ext-ms-')) or (Path(os.environ['SystemRoot'])/'System32'/dependency).is_file(),f'Unbundled dependency: {dependency}'
        environment=os.environ.copy()
        for name in list(environment):
            if name.startswith(('GST_','SYSTEM_DEPS_','ORBITCHAT_','SLINT_')):environment.pop(name)
        environment.update(DISABLE_TELEMETRY='1',PATH=str(destination)+os.pathsep+str(Path(os.environ['SystemRoot'])/'System32'),GST_REGISTRY=str(destination/'test-registry.bin'),GST_PLUGIN_SYSTEM_PATH_1_0=str(destination/'lib/gstreamer-1.0'))
        for action in ['--build-info','--verify-ui','--verify-ux','--verify-fonts','--verify-tray','--verify-notifications','--verify-media']:
            subprocess.run([str(destination/'orbitchat.exe'),action],cwd=destination,env=environment,check=True)
        summary={'source':'local-process','platform':'windows','complete_package':True,'dll_count':len(packaged),'checks':['PE normal/delay imports','no JS/Python runtime','extracted build-info','extracted headless UI','extracted keyboard/avatar regressions','extracted Latin/emoji/CJK glyph pixels','extracted desktop controls without host shell','extracted notification/session gates without OS backend','extracted synthetic Opus/video playback and PCM meter'],'exit_code':0}
        (root/'artifacts/portable-verification.json').write_text(json.dumps(summary,indent=2),encoding='utf-8')
print('PASS: complete portable Rust package, actual native UI and media without the development SDK')
