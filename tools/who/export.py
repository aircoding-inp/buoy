"""export.py <net.pt>: -> plugins/who/src/who.bin: for each layer scale and offset of each kernel as f32, then the weights as i8."""
import torch,numpy as np,sys
s=torch.load(sys.argv[1],map_location='cpu'); out=b''
for i in range(6):
    w=s[f'c.{i}.weight'].numpy(); b=s[f'c.{i}.bias'].numpy(); k=np.abs(w).reshape(len(w),-1).max(1)/127+1e-12
    out+=np.stack([k,b],1).astype('<f4').tobytes()+np.round(w/k[:,None,None,None]).astype(np.int8).tobytes()
open(__file__.replace('\\','/').rsplit('/',1)[0]+'/../../plugins/who/src/who.bin','wb').write(out); print(len(out))
