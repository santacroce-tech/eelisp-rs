import re,subprocess,sys
import os,tempfile
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)),"..",".."))
S=tempfile.mkdtemp(prefix="eelisp-probe-"); [os.makedirs(S+"/"+x) for x in ("bad","names")]
src=open("scripts/probes/malformed_forms.py").read()
ns={"__file__":os.path.abspath("scripts/probes/malformed_forms.py")}; exec(src[:src.index("ctx={")],ns); fs=ns["fs"]
def p(form,*a):
    open(S+"/bad/p.eel","w").write("(def v 7) (println (try "+form+" (catch e \"ok\")))")
    r=subprocess.run(["./target/release/eelisp",*a,S+"/bad/p.eel"],capture_output=True,text=True)
    m=re.search(r"panicked at (\S+?):\n(.*)",r.stderr)
    return (m.group(1)+" "+m.group(2)) if m else None
print("special forms:")
for f in fs:
    i,c=p(f),p(f,"--compiled")
    if i or c: print(f"  {f:24} interp: {i or '-':62} compiled: {c or '-'}")
names=subprocess.run(["grep","-ohE",r'b!\("[^"]+"',"src/builtins.rs"],capture_output=True,text=True).stdout
names=re.findall(r'"([^"]+)"',names)
bad=[n for n in names if n not in("exit","quit","read-line","input") and p(f"({n})")]
print(f"builtins of src/builtins.rs called with no arguments: {len(names)} tried, {len(bad)} panic:",*bad)
