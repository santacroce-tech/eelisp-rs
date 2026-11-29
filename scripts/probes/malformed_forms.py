import subprocess,sys,os
import os,tempfile
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)),"..",".."))
S=tempfile.mkdtemp(prefix="eelisp-probe-"); [os.makedirs(S+"/"+x) for x in ("bad","names")]
exe="./target/release/eelisp"
forms="""(if) (if v) (if v v v v) (def) (def v) (def 5 v) (def "s" v) (def (5) v) (def () v) (def (g)) (def v v v)
(defn) (defn g) (defn g (a)) (defn 5 (a) a) (defn g a a) (defn g 5 v) (defun g) (fn) (fn v) (fn 5 v) (fn (a)) (fn ()) (lambda) (lambda v v) (fn (5) v) (fn (a .) a) (fn (a . b c) c)
(defmacro) (defmacro m) (defmacro m (a)) (defmacro 5 (a) a) (defmacro m a a)
(set!) (set! v) (set! 5 v) (set! (f) v) (set! (f) 1) (set! v 1 2) (set! nosuch v) (set! (v) (error "ran"))
(let) (let v) (let 5 v) (let (a)) (let (a) v) (let (a v)) (let (a v b) a) (let (5 v) v) (let ((a v)) a) (let ((a)) v) (let ((5 v)) v) (let (()) v) (let () v) (let ()) (let ((a v) 5) a) (let (5) v) (let ((a v b)) a)
(loop) (loop (i v)) (loop v v) (loop 5 v) (loop (i) v) (loop (i v) i v) (loop (5 v) v) (loop ((i v)) v)
(recur) (recur v) (loop (i 0) (if (= i 0) (recur 1 2 3) i)) (loop (i 0 j v) (if (= i 0) (recur 1) j))
(cond) (cond v) (cond true) (cond v v v) (cond else v) (cond false v) (cond otherwise)
(and) (or) (do) (begin) (quote) (quote v v) (quasiquote) (quasiquote v v) (unquote v) (unquote-splicing v) `(,@v) `(1 ,@v) `(1 ,v) `(unquote) `(unquote v v)
(try) (try v (catch)) (try (error "x") (catch)) (try (error "x") (catch e)) (try (error "x") (catch 5 v)) (try (error "x") (catch (e) v)) (try (catch e v)) (catch e v) (try v (catch e v) v)
(for-each) (for-each i) (for-each i v) (for-each i (list v)) (for-each 5 (list v) v) (for-each 5 (error "ran") v) (for-each (i) (list v) v) (for-each i v v) (for-each i nil v)
(defn g (a) (nosuch a)) (v) (v 1) (()) ((list)) (nil) ("s" 1) (:k {:k v}) (. v)""".split("\n")
# split forms at top level
def split(t):
    out=[];d=0;cur="";s=False
    for c in t:
        if c=='"': s=not s
        if not s:
            if c in"({": d+=1
            if c in")}": d-=1
        if c==" " and d==0 and not s:
            if cur: out.append(cur)
            cur=""
        else: cur+=c
    if cur: out.append(cur)
    return out
fs=[f for l in forms for f in split(l)]
ctx={"top":"(def v 7) (println (try %s (catch e (str (dict-get e :kind) \" \" (dict-get e :message)))))",
"param":"(defn f (v) %s) (println (try (f 7) (catch e (str (dict-get e :kind) \" \" (dict-get e :message)))))",
"arg":"(defn f (v) (list %s)) (println (try (f 7) (catch e (str (dict-get e :kind) \" \" (dict-get e :message)))))",
"closure":"(defn f (v) (fn () %s)) (println (try ((f 7)) (catch e (str (dict-get e :kind) \" \" (dict-get e :message)))))",
"in-if":"(defn f (v) (if %s :t :f)) (println (try (f 7) (catch e (str (dict-get e :kind) \" \" (dict-get e :message)))))",
"let":"(println (try (let (v 7) %s) (catch e (str (dict-get e :kind) \" \" (dict-get e :message)))))",
"unused":"(defn f (v) (if false %s :ok)) (println (try (f 7) (catch e (str (dict-get e :kind) \" \" (dict-get e :message)))))"}
def run(src,*a):
    open(S+"/bad/t.eel","w").write(src)
    try: r=subprocess.run([exe,*a,S+"/bad/t.eel"],capture_output=True,text=True,timeout=10)
    except subprocess.TimeoutExpired: return "TIMEOUT"
    o=(r.stdout+r.stderr).strip().split("\n")[-1]
    return o if r.returncode>=0 else f"CRASH {r.returncode} "+o
n=0;d={}
for f in fs:
    for c,t in ctx.items():
        src=t.replace("%s",f); n+=1
        i=run(src); k=run(src,"--compiled")
        if i!=k: d.setdefault((f,i[:75],k[:95]),[]).append(c)
print(f"{len(fs)} forms, {n} programs, {sum(map(len,d.values()))} differ, {len({k[0] for k in d})} forms")
for (f,i,k),cs in d.items(): print(f"{f:38} [{','.join(cs)}]\n      interp:   {i}\n      compiled: {k}")
