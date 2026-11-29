import re,subprocess,sys
import os,tempfile
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)),"..",".."))
S=tempfile.mkdtemp(prefix="eelisp-probe-"); [os.makedirs(S+"/"+x) for x in ("bad","names")]
exe="./target/release/eelisp"
src=open("src/compiler.eel").read()+open("src/reader.eel").read()
code=re.sub(r'"(\\.|[^"\\])*"',' ',re.sub(r';.*','',src))
used=set(re.findall(r"[^\s()'`,{}\[\]]+",code))
def run(t,*f):
    open(S+"/names/t.eel","w").write(t)
    try: r=subprocess.run([exe,*f,S+"/names/t.eel"],capture_output=True,text=True,timeout=10)
    except subprocess.TimeoutExpired: return "HANG"
    return "PANIC" if "panicked" in r.stderr else (r.stdout+r.stderr).strip().split("\n")[-1][:110]
specials="quote quasiquote if do begin def defn defun fn lambda defmacro set! let cond loop try recur and or for-each true false nil".split()
glob=[n for n in sorted(used) if n not in specials and not n.startswith(("compiler-","reader-",":")) and not re.match(r"^-?\d",n)]
# only names that are global builtins/prelude functions or macros
glob=[n for n in glob if "Undefined" not in run(f"(println (type {n}))")]
body='(println (let (a 1 b (list 1 2)) (cond (= a 2) :no true {:v (str "x" a) :n b})))'
want=run(body)
print(len(glob),"globals used by the compiler and reader:",*glob)
for label,d in(("redefined as a function with other behaviour",lambda n:f"(defn {n} (. args) :mine)\n"),("redefined as a value",lambda n:f"(def {n} 5)\n")):
    bad=[];same=[]
    for n in glob:
        t=d(n)+"(defn other (q) (if q 1 2))\n"+'(println (list (other true) (other nil)))'
        i,c=run(t),run(t,"--compiled")
        if i!=c: bad.append((n,i,c))
    print(f"\n{label}: {len(bad)} of {len(glob)} break compiled code for a program that doesn't use them")
    print("  ",*[b[0] for b in bad])
    for b in bad[:5]: print("   ",b)
print()
for t in ["(defn second (xs) (nth xs 2))","(defn take (xs n) xs)","(defn last (xs) (nth xs 0))","(defn drop (xs n) xs)","(defn some? (x) (not (nil? x)))","(def list (list 1 2))","(defn filter (xs f) xs)","(defn reverse (s) s)"]:
    p=t+'\n(defn f (x) (let (y (+ x 1)) (cond (= y 2) :two true :other)))\n(println (f 1))'
    print(f"{t:36} interp: {run(p):12} compiled: {run(p,'--compiled')}")
