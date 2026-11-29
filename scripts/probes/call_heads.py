import subprocess,sys,collections
import os,tempfile
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)),"..",".."))
S=tempfile.mkdtemp(prefix="eelisp-probe-"); [os.makedirs(S+"/"+x) for x in ("bad","names")]
exe="./target/release/eelisp"
# heads: (name, setup, head)
heads=[("literal","","1"),("string","",'"s"'),("keyword","",":k"),("nil","","nil"),("true","","true"),("empty list","","()"),("quoted list","","'(1 2)"),("dict","","{:a 1}"),
("global","(def h 5) ","h"),("global nil","(def h nil) ","h"),("global defined later","LATER","h"),("was function","WASFN","h"),("builtin replaced","WASBI","abs"),("builtin2 replaced","WASBI2","max"),
("undefined","","nosuch"),("local","LOCAL","l"),("captured","CAP","l"),("expression","","(list 1)"),("expression nil","","(if false 1)")]
args=["","(tick)","(tick) (tick)",'(error "arg")','(tick) (error "arg")','(tick) (tick) (tick)',"nosucharg","1","1 2"]
places={"top":"%","fn tail":"(defn f (l) %) (f 5)","argument":"(defn f (l) (list %)) (f 5)","test":"(defn f (l) (if % 1 2)) (f 5)","let":"(defn f (l) (let (x %) x)) (f 5)","body":"(defn f (l) % 1) (f 5)","closure":"(defn f (l) (fn () %)) ((f 5))","loop":"(defn f (l) (loop (i 0) %)) (f 5)","try":"(defn f (l) (try % (catch e (dict-get e :message)))) (f 5)"}
pre="(def n 0) (defn tick () (set! n (+ n 1)) n) "
progs=[]
for hn,setup,h in heads:
  for a in args:
    call=f"({h} {a})".replace(" )",")")
    for pn,pl in places.items():
        if setup in("LOCAL",) and pn in("top","closure"): continue
        if setup=="CAP" and pn!="closure": continue
        code=pl.replace("%",call)
        if setup in("LATER","WASFN","WASBI","WASBI2"):
            if pn=="top": continue
            i=code.rindex(" (" if pn!="closure" else " ((")
            d,run=code[:i],code[i:]
            if setup=="LATER": code=d+" (def h 5)"+run
            elif setup=="WASFN": code="(defn h (a b c) 1) "+d+" (def h 5)"+run
            elif setup=="WASBI": code=d+" (def abs 5)"+run
            else: code=d+" (def max 5)"+run
            st=""
        else: st="" if setup in("LOCAL","CAP") else setup
        progs.append((hn,a,pn,pre+st+code))
def run(src,*f):
    # last form inside try, then n
    open(S+"/nc.eel","w").write(src)
    r=subprocess.run([exe,*f,S+"/nc.eel"],capture_output=True,text=True)
    return r
# batch via one file per program
def wrap(src):
    # split last form
    d=0;i=len(src)
    for k in range(len(src)-1,-1,-1):
        if src[k]==")": d+=1
        if src[k]=="(":
            d-=1
            if d==0: i=k; break
    return src[:i]+"(println (list (try "+src[i:]+' (catch e (list (dict-get e :kind) (dict-get e :message)))) n))'
by=collections.Counter();ex={};n=0;tot=collections.Counter()
for hn,a,pn,src in progs:
    w=wrap(src); o=[]
    for f in((),("--compiled",)):
        r=run(w,*f); t=(r.stdout+r.stderr).strip().split("\n")[-1]; o.append("PANIC" if "panicked" in r.stderr else t)
    tot[hn]+=1
    if o[0]!=o[1] or "PANIC" in o: n+=1; by[hn]+=1; ex.setdefault((hn,a),(pn,o)); 
print(len(progs),"programs,",n,"differ or panic")
for h,c in by.items(): print(f"  {h:22}{c} of {tot[h]}")
seen=collections.Counter()
for (h,a),(pn,o) in ex.items():
    seen[h]+=1
    if seen[h]<=2: print(f"{h:20} args {a or '-':22} [{pn}]\n     interp:   {o[0]}\n     compiled: {o[1]}")
