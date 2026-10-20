import pathlib,subprocess,re,difflib,json
files=['screenshare/src/backend.rs','screenshare/src/chat.rs']
def formatted(path,text):
 p=pathlib.Path('work/stage-d/fmt')/pathlib.Path(path).name;p.write_text(text)
 subprocess.run(['docker','exec','orbitchat-stage-d-rust','rustfmt','--edition','2021','--config','skip_children=true',str(p)],check=True)
 return p.read_text()
def ranges(path):
 diff=subprocess.check_output(['git','diff','--unified=0','HEAD','--',path],text=True)
 return [(int(a)-1,int(a)-1+int(b or 1)) for a,b in re.findall(r'@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@',diff)]
result=[]
for path in files:
 p=pathlib.Path(path)
 for _ in range(3):
  original=p.read_text();a=original.splitlines(True);b=formatted(path,original).splitlines(True);changed=ranges(path)
  edits=[(i,j,x,y) for op,i,j,x,y in difflib.SequenceMatcher(None,a,b,autojunk=False).get_opcodes() if op!='equal' and any(i<end and max(j,i+1)>start for start,end in changed)]
  if not edits:break
  for i,j,x,y in reversed(edits):a[i:j]=b[x:y]
  p.write_text(''.join(a))
 remaining=[(i,j) for op,i,j,_,_ in difflib.SequenceMatcher(None,p.read_text().splitlines(True),formatted(path,p.read_text()).splitlines(True),autojunk=False).get_opcodes() if op!='equal']
 overlap=[(i,j) for i,j in remaining if any(i<end and max(j,i+1)>start for start,end in ranges(path))]
 base=subprocess.check_output(['git','show','HEAD:'+path],text=True)
 base_hunks=sum(op!='equal' for op,*_ in difflib.SequenceMatcher(None,base.splitlines(True),formatted(path,base).splitlines(True),autojunk=False).get_opcodes())
 result.append({'file':path,'unformatted_changed_hunks':len(overlap),'remaining_existing_hunks':len(remaining),'base_unformatted_hunks':base_hunks})
 assert not overlap,result
print(json.dumps(result,indent=2))
pathlib.Path('screenshare/docs/stage-d-evidence/format-scope.json').write_text(json.dumps(result,indent=2)+'\n')
