"""Bundle only selected non-GPL GStreamer plugins and their actual PE dependencies."""
import hashlib,importlib.util,json,os,re,shutil,subprocess,tarfile,urllib.request
from pathlib import Path
spec=importlib.util.spec_from_file_location('pe_imports',Path(__file__).with_name('pe-imports.py'));pe=importlib.util.module_from_spec(spec);spec.loader.exec_module(pe)
PLUGINS=['coreelements','playback','typefindfunctions','app','autodetect','audioconvert','audioresample','audiotestsrc','videoconvertscale','videorate','videotestsrc','volume','opus','opusparse','ogg','vorbis','flac','wavparse','mpg123','audioparsers','isomp4','matroska','vpx','wasapi2','mediafoundation','level','videoparsersbad','openh264','libav']
def bundle(stage,sdk,redist):
    candidates={path.name.lower():path for directory in [sdk/'bin',redist] for path in directory.glob('*.dll')}
    pending=list(stage.glob('*.exe'));licenses=[];destination=stage/'lib/gstreamer-1.0';destination.mkdir(parents=True)
    environment=os.environ.copy();environment['PATH']=str(sdk/'bin')+os.pathsep+environment['PATH'];environment['GST_PLUGIN_SYSTEM_PATH_1_0']=str(sdk/'lib/gstreamer-1.0');environment['GST_REGISTRY']=str(stage/'inspection-registry.bin')
    for name in PLUGINS:
        source=sdk/'lib/gstreamer-1.0'/f'gst{name}.dll';shutil.copy2(source,destination/source.name);pending.append(destination/source.name)
        result=subprocess.run([str(sdk/'bin/gst-inspect-1.0.exe'),name],env=environment,capture_output=True,text=True,encoding='utf-8',check=True)
        def field(label):
            match=re.search(r'^\s*'+label+r'\s+(.+)$',result.stdout,re.M);return match.group(1).strip() if match else None
        license_name=field('License');assert license_name and 'GPL' not in license_name.replace('LGPL',''),f'Unapproved plugin license: {name}'
        licenses.append({'plugin':name,'version':field('Version'),'license':license_name,'source_module':field('Source module'),'sha256':hashlib.sha256(source.read_bytes()).hexdigest()})
    visited=set();bundled=[]
    while pending:
        binary=pending.pop()
        if binary.name.lower() in visited:continue
        visited.add(binary.name.lower())
        for name in pe.imports(binary):
            if name in candidates:
                source=candidates[name];target=stage/source.name
                if not target.exists():shutil.copy2(source,target);bundled.append({'dll':source.name,'sha256':hashlib.sha256(source.read_bytes()).hexdigest()})
                pending.append(target)
            elif name.startswith(('api-ms-','ext-ms-')) or (Path(os.environ['SystemRoot'])/'System32'/name).exists():pass
            else:raise RuntimeError(f'Missing portable runtime dependency: {name}')
    (stage/'media-inventory.json').write_text(json.dumps({'gstreamer':'1.28.7','plugins':licenses,'dlls':sorted(bundled,key=lambda item:item['dll']),'codec_scope':'Opus/Ogg, WAV, MP3, FLAC, Vorbis, WebM/VP8/VP9, MP4/H.264 and libav software decoders. Windows Media Foundation encoders depend on OS support. No hardware encoder is claimed.'},indent=2),encoding='utf-8')
    # The metadata-only inspection registry contains staging paths and is not distributed.
    registry=stage/'inspection-registry.bin'
    if registry.exists():registry.unlink()
    notices=stage/'licenses/native-media';notices.mkdir(parents=True)
    for module in ['gstreamer','gst-plugins-base','gst-plugins-good','gst-plugins-bad','gst-libav']:
        url=f'https://gstreamer.freedesktop.org/src/{module}/{module}-1.28.7.tar.xz'
        archive=sdk.parent/f'{module}-1.28.7.tar.xz'
        if not archive.exists():urllib.request.urlretrieve(url,archive)
        with tarfile.open(archive,'r:xz') as source:
            for member in source.getmembers():
                if member.isfile() and len(Path(member.name).parts)==2 and Path(member.name).name.upper().startswith(('COPYING','LICENSE','AUTHORS')):
                    (notices/(module+'-'+Path(member.name).name)).write_bytes(source.extractfile(member).read())
    (notices/'SOURCE-ACCESS.md').write_text('GStreamer source releases and build recipes: https://gstreamer.freedesktop.org/src/ and https://gitlab.freedesktop.org/gstreamer/cerbero/-/tree/1.28.7/recipes\nWindows library wheels: https://gstreamer.freedesktop.org/documentation/installing/on-windows.html\nOnly dynamically linked selected plugins are bundled; libraries may be replaced with compatible rebuilt versions. Cargo and libwebrtc license texts are included separately.\n',encoding='utf-8')
    return len(bundled),len(licenses)
