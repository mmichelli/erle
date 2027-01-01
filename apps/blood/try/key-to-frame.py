# key-to-frame.py LOG [START_MS]: from a WAYLAND_DEBUG=1 log of the program, the time from each key going down to the next frame it hands to the desktop.
import re,sys,statistics
keys=[];commits=[];first=None
pat=re.compile(r'^\[\s*(\d+):(\d+):(\d+)\.(\d+)\]\s*(?:\{[^}]*\}\s*)?(-> )?(\w+)#(\d+)\.(\w+)\((.*)\)')
attached=False
for line in open(sys.argv[1],errors='replace'):
    m=pat.match(line)
    if not m: continue
    t=(int(m[1])*3600+int(m[2])*60+int(m[3]))*1000+int(m[4])/1000; out=bool(m[5]); iface=m[6]; name=m[8]; args=m[9]
    if first is None: first=t
    if not out and iface=='wl_keyboard' and name=='key' and args.rstrip().endswith(', 1'): keys.append(t)
    if out and iface=='wl_surface' and name=='attach' and 'nil' not in args: attached=True
    if out and iface=='wl_surface' and name=='commit':
        if attached: commits.append(t)
        attached=False
lat=[]
j=0
for k in keys:
    while j<len(commits) and commits[j]<k: j+=1
    if j<len(commits): lat.append(commits[j]-k)
if not lat and len(sys.argv)<3: print("no keys seen", len(keys), len(commits)); sys.exit()
if len(sys.argv)>2:
    t0=int(sys.argv[2])%86400000
    print(f"from the start of the program: first word to the desktop after {first-t0:.0f} ms, first frame with a picture after {commits[0]-t0:.0f} ms, frames in the first 2 s: {sum(1 for c in commits if c-t0<2000)}")
    sys.exit()
lat.sort()
q=lambda p: lat[min(len(lat)-1,int(p*len(lat)))]
print(f"keys {len(keys)}  frames {len(commits)}  median {statistics.median(lat):.1f} ms  p90 {q(.9):.1f}  p99 {q(.99):.1f}  worst {lat[-1]:.1f}  best {lat[0]:.1f}")
if len(sys.argv)>2:
    t0=int(sys.argv[2])%86400000
    print(f"from the start of the program: first word to the desktop after {first-t0:.0f} ms, first frame with a picture after {commits[0]-t0:.0f} ms")
