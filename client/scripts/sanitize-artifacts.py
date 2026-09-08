"""Allowlisted export; raw profiles/network bodies never become CI artifacts."""
import json
import os
from pathlib import Path
import re
import shutil
import sys
import zipfile

SECRET_KEYS = re.compile(r"password|secret|token|cookie|authorization|credential", re.I)
SECRETS = ["Orbit synthetic account password"] + [v for k,v in os.environ.items() if SECRET_KEYS.search(k) and len(v)>=6]

def redact(text):
    for secret in SECRETS:
        text = text.replace(secret, "[redacted]")
    text = re.sub(r"Bearer\s+[^\s\"']+", "Bearer [redacted]", text, flags=re.I)
    text = re.sub(r"eyJ[\w-]+\.[\w-]+\.[\w-]+", "[redacted-jwt]", text)
    return text

def clean(value):
    if isinstance(value, dict):
        return {k: ("[redacted]" if SECRET_KEYS.search(k) or k in ("headers", "postData", "storageState", "value", "text", "_sha1") else clean(v)) for k,v in value.items()}
    if isinstance(value, list): return [clean(v) for v in value]
    if isinstance(value, str): return redact(value)
    return value

def sanitize_trace(source, target):
    with zipfile.ZipFile(source) as inp, zipfile.ZipFile(target,"w",zipfile.ZIP_DEFLATED) as out:
        for item in inp.infolist():
            if item.file_size > 32*1024*1024: raise ValueError("Oversized trace member")
            name=item.filename
            if ".." in Path(name).parts or name.startswith(("/","\\")): raise ValueError("Unsafe trace member")
            if name.endswith((".trace", ".network", ".stacks")):
                lines=[]
                for line in inp.read(item).decode("utf-8").splitlines():
                    if line.strip(): lines.append(json.dumps(clean(json.loads(line))))
                out.writestr(name,"\n".join(lines)+"\n")
            elif name.endswith((".png", ".jpeg", ".jpg", ".css")):
                out.writestr(name,inp.read(item))
            # Arbitrary response bodies, source files, cookies and storage are omitted.

def export(source, output):
    source=Path(source).resolve();output=Path(output).resolve()
    if output.parent != source or output.name != "public": raise ValueError("Output must be source/public")
    output.mkdir(exist_ok=True)
    count=0
    for p in list(source.rglob("*")):
        if output in p.parents or p.is_symlink() or not p.is_file(): continue
        relative=p.relative_to(source)
        if any("user-data" in x or "profile" in x and x != p.name for x in relative.parts): continue
        if "report" in relative.parts or p.suffix not in (".png",".webm",".log",".json",".txt",".zip"): continue
        if p.stat().st_size > 256*1024*1024: raise ValueError("Oversized artifact")
        target=output/relative;target.parent.mkdir(parents=True,exist_ok=True)
        if p.suffix==".zip":
            if "trace" not in p.name: continue
            sanitize_trace(p,target)
        elif p.suffix in (".png",".webm"): shutil.copyfile(p,target)
        else:
            text=p.read_text(encoding="utf-8",errors="replace")
            if p.suffix==".json": text=json.dumps(clean(json.loads(text)),indent=2)
            target.write_text(redact(text),encoding="utf-8")
        count+=1
    (output/"export.json").write_text(json.dumps({"files":count,"policy":"allowlisted; profiles, network bodies and sensitive trace fields omitted"}),encoding="utf-8")
    return count

if __name__ == "__main__":
    root=Path(sys.argv[1]).resolve()
    export(root,root/"public")
    if "--purge-raw" in sys.argv[2:]:
        for p in root.iterdir():
            if p.name=="public": continue
            if p.is_symlink(): p.unlink(); continue
            if p.resolve().parent != root: raise ValueError("Refusing cleanup outside run directory")
            if p.is_dir(): shutil.rmtree(p)
            else: p.unlink()
