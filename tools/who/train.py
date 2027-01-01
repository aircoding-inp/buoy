"""train.py <steps> <seconds at most> [<net.pt to go on from>]: the net of plugins/who, from data.npz. What is in plugins/who/src/who.bin had 4600 steps
and 12000 more, with a batch of 512."""
import torch,torch.nn as nn,torch.nn.functional as F,numpy as np,time,sys
torch.manual_seed(0); import os; D='cpu' if os.environ.get('CPU') else 'cuda'; z=np.load('data.npz')
if D=='cuda': L=torch.tensor(z['line']).to(D); G=torch.tensor(z['ground']).to(D); T=torch.tensor(z['tgt']).long().to(D); N=torch.tensor(z['n']).long().to(D)
def conv(c,x):
    n,_,h,w=x.shape; (kh,kw),(ph,pw),(sh,sw)=c.kernel_size,c.padding,c.stride
    u=F.unfold(x,(kh,kw),padding=(ph,pw),stride=(sh,sw)); o=torch.einsum('oi,nil->nol',c.weight.flatten(1),u)+c.bias[:,None]
    return o.view(n,-1,(h+2*ph-kh)//sh+1,(w+2*pw-kw)//sw+1)
ink=torch.cat([(L[i:i+5000].float()/255).sum((1,2)) for i in range(0,len(L),5000)])/N.clamp(min=1); thin=(ink[:-2000]<ink[:-2000].quantile(.25)).nonzero()[:,0]; P=torch.cat([torch.arange(len(L)-2000,device=D),thin,thin])
class Net(nn.Module):
    def __init__(s):
        super().__init__(); s.c=nn.ModuleList([nn.Conv2d(1,12,5,(2,1),2),nn.Conv2d(12,20,3,(2,2),1),nn.Conv2d(20,32,3,(2,1),1),nn.Conv2d(32,48,(4,5),1,(0,2)),nn.Conv2d(48,48,(1,5),1,(0,2)),nn.Conv2d(48,12,1)])
    def forward(s,x):
        x=x-x.mean((1,2,3),keepdim=True); x=x/(x.std((1,2,3),keepdim=True)+.02)
        for i,c in enumerate(s.c): x=conv(c,x) if x.is_cuda else c(x); x=x if i==5 else F.relu(x)
        return x[:,:,0]   # batch, 12, 104
def U(n,a,b): return torch.rand(n,1,1,1,device=D)*(b-a)+a
def blur(x,s):   # one width for all in the batch
    k=torch.exp(-torch.arange(-3,4,device=D)**2/(2*s*s)); k=(k/k.sum()); y=sum(q*torch.roll(x,j-3,3) for j,q in enumerate(k)); return sum(q*torch.roll(y,j-3,2) for j,q in enumerate(k))
def batch(n):
    i=P[torch.randint(0,len(P),(n,),device=D)]; return mix(i),T[i],N[i]
def mix(i):
    n=len(i); m=L[i].float()[:,None]/255; g=G[torch.randint(0,len(G),(n,),device=D)].float()[:,None]/255
    flat=(torch.rand(n,1,1,1,device=D)<.25).float(); g=g*(1-flat)+U(n,0,1)*flat+0*g
    g=(g*U(n,.3,1.1)+U(n,-.1,.3)).clamp(0,1)
    edge=blur(F.max_pool2d(m,3,1,1),.5+torch.rand(1).item()*1.2); sh=torch.roll(edge,(1,1),(2,3)); edge=torch.where(torch.rand(n,1,1,1,device=D)<.5,edge,sh)
    g=g*(1-edge*U(n,0,1)*(torch.rand(n,1,1,1,device=D)<.7))
    a=U(n,.35,1); c=U(n,.7,1); x=g*(1-m*a)+c*m*a
    if torch.rand(1)<.5: x=blur(x,.3+torch.rand(1).item()*.7)
    if torch.rand(1)<.2:   # a smaller window: its pixels repeat when it is made larger
        k=int(torch.randint(130,200,(1,))); x=F.interpolate(F.interpolate(x,size=(round(32*k/208),k),mode='area'),size=(32,208),mode='nearest')
    return (x+torch.randn_like(x)*U(n,0,.04)).clamp(0,1)
def read(o):
    """digits with the certainty of the weakest, by the best path"""
    p=o.softmax(1); v,k=p.max(1); out=[]
    for a,b in zip(k.tolist(),v.tolist()):
        s=[];last=0
        for c,q in zip(a,b):
            if c and c!=last: s.append([c,q])
            elif c: s[-1][1]=max(s[-1][1],q)
            last=c
        out.append(s)
    return out
if __name__=='__main__':
    net=Net().to(D); net.load_state_dict(torch.load(sys.argv[3])) if len(sys.argv)>3 else None; print(sum(p.numel() for p in net.parameters())); S=int(sys.argv[1]); opt=torch.optim.AdamW(net.parameters(),3e-3,weight_decay=1e-4); sch=torch.optim.lr_scheduler.OneCycleLR(opt,4e-3,S,pct_start=.1); t=time.time(); avg=0
    for k in range(S):
        x,y,n=batch(512); o=net(x).log_softmax(1).permute(2,0,1); l=F.ctc_loss(o.cpu() if 0 else o,y,torch.full((512,),104,device=D),n,zero_infinity=True)
        opt.zero_grad(); l.backward(); nn.utils.clip_grad_norm_(net.parameters(),1.); opt.step(); sch.step(); avg=avg*.98+l.item()*.02
        if k%200==199: print(k+1,round(avg,4),round(time.time()-t),flush=True)
        if k%1000==999: torch.save(net.state_dict(),'net.pt')
        if time.time()-t>float(sys.argv[2]): print('stopped',k); break
    torch.save(net.state_dict(),'net.pt'); net.eval(); i=torch.arange(len(L)-2000,len(L),device=D)
    with torch.no_grad(): r=read(net(mix(i)))
    print('synthetic, whole line right:',np.mean([[c for c,_ in a]==T[j][:N[j]].tolist() for a,j in zip(r,i)]))
