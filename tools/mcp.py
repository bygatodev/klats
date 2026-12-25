# Проба мосту: python3 tools/mcp.py <команда...>
import json,subprocess,sys,threading,time
class S:
    def __init__(s,cmd): s.p=subprocess.Popen(cmd,stdin=subprocess.PIPE,stdout=subprocess.PIPE); s.n=0; s.r={}; threading.Thread(target=s.rd,daemon=True).start()
    def rd(s):
        for l in s.p.stdout: m=json.loads(l); s.r[m.get("id")]=m
    def go(s,m,**p): s.n+=1; s.p.stdin.write((json.dumps({"jsonrpc":"2.0","id":s.n,"method":m,"params":p})+"\n").encode()); s.p.stdin.flush(); return s.n
    def get(s,i,t=60):
        e=time.time()+t
        while i not in s.r:
            if time.time()>e: raise SystemExit("нема відповіді")
            time.sleep(.02)
        return s.r[i]
    def tool(s,n,**a): return s.go("tools/call",name=n,arguments=a)
    def txt(s,i,t=60): r=s.get(i,t)["result"]; return r["isError"],r["content"][0]["text"]
