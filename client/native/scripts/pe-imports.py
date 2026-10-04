"""Read normal/delay PE import names without loading or executing the image."""
import struct
def imports(path):
    data=path.read_bytes();pe=struct.unpack_from('<I',data,0x3c)[0]
    if data[pe:pe+4]!=b'PE\0\0':raise ValueError('Expected PE image')
    count=struct.unpack_from('<H',data,pe+6)[0];optional_size=struct.unpack_from('<H',data,pe+20)[0];optional=pe+24
    magic=struct.unpack_from('<H',data,optional)[0];directory=optional+(112 if magic==0x20b else 96)
    sections=[]
    for index in range(count):
        size,address,raw_size,raw=struct.unpack_from('<IIII',data,optional+optional_size+index*40+8);sections.append((address,max(size,raw_size),raw))
    def offset(address):
        return next(raw+address-start for start,size,raw in sections if start<=address<start+size)
    result=set()
    for index,stride,name_offset in [(1,20,12),(13,32,4)]:
        address=struct.unpack_from('<I',data,directory+index*8)[0]
        if not address:continue
        position=offset(address)
        while any(data[position:position+stride]):
            name=offset(struct.unpack_from('<I',data,position+name_offset)[0]);result.add(data[name:data.index(0,name)].decode('ascii').lower());position+=stride
    return result
