"""Prepare official verified library wheels as a private Rust SDK, without installers.

Only C libraries/CLI/plugins are copied; Python bindings and GPL plugin packages
are not part of the native distribution. Import libs are generated from exports.
"""
from pathlib import Path
import argparse,hashlib,json,shutil,struct,subprocess,urllib.request,zipfile

parser=argparse.ArgumentParser()
parser.add_argument('--root',required=True)
parser.add_argument('--msvc',required=True)
args=parser.parse_args()
root=Path(args.root).resolve();root.mkdir(parents=True,exist_ok=True)
sdk=root/'gstreamer';sdk.mkdir(exist_ok=True)
for package in ['gstreamer_ext_runtime','gstreamer_libs','gstreamer_plugins_libs','gstreamer_cli','gstreamer_plugins']:
    info=json.load(urllib.request.urlopen(f'https://pypi.org/pypi/{package}/1.28.7/json'))
    item=next(item for item in info['urls'] if 'win_amd64' in item['filename'])
    archive_path=root/item['filename']
    if not archive_path.exists():urllib.request.urlretrieve(item['url'],archive_path)
    assert hashlib.sha256(archive_path.read_bytes()).hexdigest()==item['digests']['sha256']
    with zipfile.ZipFile(archive_path) as archive:
        for name in archive.namelist():
            marker=f'/purelib/{package}/'
            if marker not in name or name.endswith('/'):continue
            relative=Path(name.split(marker,1)[1]);assert not relative.is_absolute() and '..' not in relative.parts
            if relative.suffix in ('.pyd','.py','.pyc'):continue
            target=sdk/relative;target.parent.mkdir(parents=True,exist_ok=True)
            target.write_bytes(archive.read(name))

library_dir=sdk/'lib';library_dir.mkdir(exist_ok=True)
def exports(binary):
    data=binary.read_bytes();pe=struct.unpack_from('<I',data,0x3c)[0];count=struct.unpack_from('<H',data,pe+6)[0];optional_size=struct.unpack_from('<H',data,pe+20)[0];optional=pe+24
    sections=[]
    for index in range(count):
        virtual_size,virtual,raw_size,raw=struct.unpack_from('<IIII',data,optional+optional_size+index*40+8)
        sections.append((virtual,max(virtual_size,raw_size),raw))
    def offset(address):
        return next(raw+address-virtual for virtual,size,raw in sections if virtual<=address<virtual+size)
    table=offset(struct.unpack_from('<I',data,optional+112)[0]);names_count=struct.unpack_from('<I',data,table+24)[0];names=offset(struct.unpack_from('<I',data,table+32)[0])
    result=[]
    for index in range(names_count):
        start=offset(struct.unpack_from('<I',data,names+index*4)[0]);result.append(data[start:data.index(0,start)].decode('ascii'))
    return result
libraries=['glib-2.0','gobject-2.0','gio-2.0','gmodule-2.0','gstreamer-1.0','gstbase-1.0','gstapp-1.0','gstaudio-1.0','gstvideo-1.0']
for name in libraries:
    binary=sdk/'bin'/(name+'-0.dll');definition=library_dir/(name+'.def')
    definition.write_text('LIBRARY '+binary.name+'\nEXPORTS\n'+'\n'.join(exports(binary))+'\n',encoding='ascii')
    subprocess.run([str(Path(args.msvc)/'bin/Hostx64/x64/lib.exe'),'/NOLOGO','/MACHINE:X64','/DEF:'+str(definition),'/OUT:'+str(library_dir/(name+'.lib'))],check=True)
print(json.dumps({'root':str(sdk),'version':'1.28.7','import_libraries':len(libraries),'gpl_packages':False}))
