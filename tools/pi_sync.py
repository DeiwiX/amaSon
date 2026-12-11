# uso: python3 -I pi_sync.py requisitos.md respuestas.json  -> actualiza filas PI en sitio
import sys,json,re
md,js=sys.argv[1],sys.argv[2]
s=open(md,encoding='utf-8').read();A=json.load(open(js,encoding='utf-8'))
def clean(t):return ' '.join(str(t).replace('|','\\|').split())
n=0
for pid,a in A.items():
    pat=re.compile(r'^\|\s*\*\*'+re.escape(pid)+r'\*\*\s*\|(.*)\|\s*(Resuelto|Parcial|Pendiente)[ \t]*\|[ \t]*$',re.M)
    m=pat.search(s)
    if not m: print('no encontrado',pid);continue
    body=re.sub(r'\s*\*\*Respuesta[^*]*\*\*.*$','',m.group(1).strip())
    meta='; '.join(x for x in [a.get('t',''),clean(a.get('src',''))] if x)
    row=f"| **{pid}** | {body} **Respuesta{(' ('+meta+')') if meta else ''}:** {clean(a['r'])} | {a['st']} |"
    s=s[:m.start()]+row+s[m.end():];n+=1
open(md,'w',encoding='utf-8').write(s);print('actualizados',n)
