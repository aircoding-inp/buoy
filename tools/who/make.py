"""make.py <folder with pictures of games>...: writes data.npz for train.py.
Lines of text with a number in them, as coverage masks (32 high, 208 wide), and backgrounds cut from the middle of game pictures."""
import glob,random,sys,os
import numpy as np
from multiprocessing import Pool
from PIL import Image,ImageDraw,ImageFont
F='C:/Windows/Fonts/'
NO='ALGER AniMe BSSYM BRUSH BRADH CHILLER COLONNA CASTEL CURLZ ENGR FELIX FORTE FREESC FRSCR FTLTLT FZSTK Gabriola GIGI HARLOW HARNG himalaya IMPRISH INFROMAN Inkfree ITCBLK ITCED ITCKR javatext JOKER JUICE KUNST LATINWD LHAND LCALL Liquid MAGNETO marlett MATURA MISTRAL MOD20 mstmc OLDENG ONYX OUTLOOK PALSCRI PAPYRUS PARCH PER PLAYBILL PRISTINA RAGE RAVIE REFSPCL SCRIPT segmdl2 SegoeIcons seguisym seguiemj seguihis SHOWG SNAP STENCIL symbol TEMPSI VINERI VIVALDI VLADIMIR webdings wingding WINGDNG GOUDYSTO MTEXTRA holomdl BROADW BAUHS GILLUB Butler_Ultra mingliub msgothic'.split()
def fonts():
    out=[]
    for f in glob.glob(F+'*.[to]t[fc]'):
        b=os.path.basename(f)
        if any(b.lower().startswith(n.lower()) for n in NO): continue
        try:
            t=ImageFont.truetype(f,40); s=[t.getmask(c).getbbox() for c in '0123456789UID:']
            if all(s) and len({bytes(t.getmask(c)) for c in '0123456789'})==10: out.append(f)
        except Exception: pass
    return out
HAN=[F+x for x in('msyh.ttc','msyhbd.ttc','Deng.ttf','Dengb.ttf','simhei.ttf') if os.path.exists(F+x)]
def one(a):
    seed,fs=a; r=random.Random(seed); f=r.choice(fs); h=r.uniform(12.5,19)       # height of a digit in pixels
    t=ImageFont.truetype(f,100); b=t.getbbox('0',anchor='ls'); size=h*100/max(20,-b[1]); K=4
    t=ImageFont.truetype(f,max(8,round(size*K)))
    n=r.choice([7,8,9,9,9,9,10,10,10,11,12,12,12]); num=''.join(r.choice('0123456789') for _ in range(n))
    if r.random()<.25: num=''.join(r.choice(r.choice(['11','17','00','88','38','69','56']) ) for _ in range(n))
    parts=[]                                                                      # (text, font, target)
    if r.random()<.15: parts.append((f"{r.randint(1,999)}ms",t,None)); parts.append((' '*r.randint(2,5),t,None))
    pre=r.choice(['UID: ','UID:','UID ','UID: ','UID：','特征码: ','ID: ',''])
    if '特' in pre: parts.append((pre,ImageFont.truetype(r.choice(HAN),round(size*K)),None))
    elif '：' in pre: parts.append((pre,ImageFont.truetype(r.choice(HAN),round(size*K)),None))
    elif pre: parts.append((pre,t,None))
    parts.append((num,t,None))
    if r.random()<.4: parts.append((' '*r.randint(2,6)+r.choice([f"{r.randint(1,999)}ms",f"{r.randint(1,99)} ms",'Enter','Q','v1.2']),t,None))
    im=Image.new('L',(208*K,32*K)); d=ImageDraw.Draw(im); sp=r.choice([0,0,0,0,r.uniform(-.4,1.2)])*K
    wide=sum(q.getlength(s)+sp*len(s) for s,q,_ in parts); x=r.uniform(-8,max(2,208-wide/K+4))*K; y=(16+h/2+r.uniform(-5,5))*K
    tgt=[]
    for s,q,_ in parts:
        for c in s:
            w=q.getlength(c); mid=x+w/2
            if c!=' ':
                d.text((x,y),c,font=q,fill=255,anchor='ls')
                if x>=-1.5*K and x+w<=(208+1.5)*K:
                    if c.isdigit(): tgt.append(int(c)+1)
                    elif not tgt or tgt[-1]!=11: tgt.append(11)
                elif mid>0 and mid<208*K and (not tgt or tgt[-1]!=11): tgt.append(11)  # a sign that is cut
            x+=w+sp
    if r.random()<.35:                                                           # as a small window was enlarged
        z=r.uniform(.6,.95); im=im.resize((round(208*z),round(32*z)),Image.BOX if r.random()<.5 else Image.BILINEAR).resize((208,32),Image.BICUBIC)
    else: im=im.resize((208,32),Image.BOX)
    return np.asarray(im,np.uint8),tgt[:28]+[0]*(28-len(tgt[:28])),min(28,len(tgt))
def ground(f):
    out=[]
    try:
        im=Image.open(f).convert('RGB'); W,H=im.size; r=random.Random(f)
        for _ in range(24):
            z=r.uniform(.5,1.6)*H/1080; w,h=round(208*z),round(32*z); x=r.randint(0,W-w); y=r.randint(round(H*.12),max(round(H*.12),round(H*.88)-h))
            out.append(np.asarray(im.crop((x,y,x+w,y+h)).resize((208,32)).convert('L'),np.uint8))
    except Exception: pass
    return out
if __name__=='__main__':
    fs=fonts(); print(len(fs),'fonts')
    pics=[f for d in sys.argv[1:] for e in('jpg','png','webp') for f in glob.glob(d+'/**/*.'+e,recursive=True)]; random.seed(0); random.shuffle(pics)
    with Pool(8) as p:
        G=sum(p.imap_unordered(ground,pics[:700],8),[]); R=p.map(one,[(i,fs) for i in range(120000)],500)
    np.savez('data.npz',ground=np.stack(G),line=np.stack([r[0] for r in R]),tgt=np.array([r[1] for r in R],np.uint8),n=np.array([r[2] for r in R])); print(len(G),len(R))
