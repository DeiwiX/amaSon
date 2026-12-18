"""Informe de la ejecución: HTML autocontenido, JSON y un .md con los fallos para corregirlos.

- `informe.html`: para leer en el navegador (sin dependencias ni red).
- `resultados.json`: todo lo medido, por si se quiere comparar entre ejecuciones.
- `fallos.md`: solo lo que falla, con la evidencia y un prompt listo para pedir la corrección.
"""

from __future__ import annotations

import datetime as dt
import html
import json
import re
from collections import Counter, defaultdict
from pathlib import Path

from .nucleo import AVISO, ERROR, FALLO, OK, ORDEN_ESTADOS, SALTADO, Contexto, Resultado, cobertura

COLORES = {OK: "#1f7a3a", AVISO: "#9a6b00", FALLO: "#b3261e", ERROR: "#7d1fa3", SALTADO: "#5f6368"}
TEXTO_ESTADO = {OK: "Correcto", AVISO: "Correcto con avisos", FALLO: "Fallo", ERROR: "Error",
                SALTADO: "Saltado"}
UMBRAL_LENTO_MS = 2000  # RNF-03 no fija cifra: se marca lo que tarda más de 2 s para revisarlo.

e = html.escape


def _peor(estados: list[str]) -> str:
    for s in ORDEN_ESTADOS:
        if s in estados:
            return s
    return SALTADO


def _insignia(estado: str) -> str:
    return f'<span class="ins" style="background:{COLORES[estado]}">{e(TEXTO_ESTADO[estado])}</span>'


def _ancla(id_: str) -> str:
    return "esc-" + re.sub(r"[^A-Za-z0-9-]", "-", id_)


def _tabla_peticiones(peticiones: list[dict], completas: bool) -> str:
    if not peticiones:
        return ""
    filas = []
    for p in peticiones:
        clase = "mal" if p["estado"] >= 500 else ("aviso" if p["estado"] >= 400 else "")
        cuerpo = ""
        if completas and (p.get("enviado") or p.get("recibido")):
            cuerpo = (f'<details><summary>cuerpos</summary><div class="cuerpos">'
                      f'<b>Enviado</b><pre>{e(p.get("enviado") or "—")}</pre>'
                      f'<b>Recibido</b><pre>{e(p.get("recibido") or "—")}</pre></div></details>')
        filas.append(f'<tr class="{clase}"><td>{e(p["metodo"])}</td><td class="ruta">{e(p["ruta"])}</td>'
                     f'<td>{p["estado"]}</td><td>{p["ms"]:.0f}</td><td>{e(p.get("quien") or "")}</td>'
                     f'<td class="rid">{e(p.get("request_id") or "")}</td><td>{cuerpo}</td></tr>')
    return ('<table class="pet"><tr><th>Método</th><th>Ruta</th><th>Código</th><th>ms</th><th>Quién</th>'
            '<th>x-request-id</th><th></th></tr>' + "".join(filas) + "</table>")


def _bloque_escenario(r: Resultado) -> str:
    es = r.escenario
    abierto = " open" if r.estado in (FALLO, ERROR) else ""
    req = " ".join(f'<span class="req">{e(x)}</span>' for x in es.requisitos)
    marcas = []
    if es.escritura:
        marcas.append("escribe datos")
    if es.irreversible:
        marcas.append("irreversible")
    pasos = "".join(
        f'<li><span class="pt" style="color:{COLORES[p.estado]}">●</span> {e(p.texto)}'
        f'{" <small>(" + str(round(p.ms)) + " ms)</small>" if p.ms else ""}'
        f'{"<div class=det>" + e(p.detalle) + "</div>" if p.detalle else ""}</li>' for p in r.pasos)
    avisos = "".join(f"<li>{e(a)}</li>" for a in r.avisos)
    motivo = f'<p class="motivo"><b>{e(TEXTO_ESTADO[r.estado])}:</b> {e(r.motivo)}</p>' if r.motivo else ""
    traza = f"<details><summary>traza de la batería</summary><pre>{e(r.traza)}</pre></details>" if r.traza else ""
    adjuntos = "".join(
        (f'<figure><a href="{e(ruta)}"><img src="{e(ruta)}" alt="{e(t)}" loading="lazy"></a>'
         f'<figcaption>{e(t)}</figcaption></figure>') if ruta.endswith((".png", ".jpg"))
        else f'<p><a href="{e(ruta)}">{e(t)}</a></p>' for t, ruta in r.adjuntos)
    return (f'<details class="esc" id="{_ancla(es.id)}"{abierto}><summary>{_insignia(r.estado)} '
            f'<b>{e(es.id)}</b> {e(es.titulo)} <small>{r.ms:.0f} ms</small></summary>'
            f'<div class="cuerpo-esc"><p>{e(es.descripcion)}</p><p>{req} '
            f'{"<small>· " + ", ".join(marcas) + "</small>" if marcas else ""}'
            f'{"<small> · depende de " + ", ".join(es.depende) + "</small>" if es.depende else ""}</p>'
            f'{motivo}{"<ol class=pasos>" + pasos + "</ol>" if pasos else ""}'
            f'{"<p><b>Avisos</b></p><ul class=avisos>" + avisos + "</ul>" if avisos else ""}'
            f'{"<div class=adjuntos>" + adjuntos + "</div>" if adjuntos else ""}'
            f'{_tabla_peticiones(r.peticiones, completas=r.estado in (FALLO, ERROR, AVISO))}{traza}</div></details>')


def generar(ctx: Contexto, resultados: list[Resultado], carpeta: Path, info: dict) -> dict[str, Path]:
    carpeta.mkdir(parents=True, exist_ok=True)
    cuenta = Counter(r.estado for r in resultados)
    por_seccion: dict[str, list[Resultado]] = defaultdict(list)
    for r in resultados:
        por_seccion[r.escenario.seccion].append(r)
    cob = cobertura(ctx) if ctx.contrato else {"total": 0, "usadas": [], "sin_usar": [], "codigos": {}}
    por_requisito: dict[str, list[Resultado]] = defaultdict(list)
    for r in resultados:
        for q in r.escenario.requisitos:
            por_requisito[q].append(r)
    errores_5xx = [p for p in ctx.todas_peticiones if p.estado >= 500]
    lentas = sorted((p for p in ctx.todas_peticiones), key=lambda p: -p.ms)[:20]
    problemas = [r for r in resultados if r.estado in (ERROR, FALLO)]

    # ------------------------------------------------------------------ JSON
    datos_json = {
        "info": info,
        "resumen": dict(cuenta),
        "escenarios": [{
            "id": r.escenario.id, "titulo": r.escenario.titulo, "seccion": r.escenario.seccion,
            "requisitos": r.escenario.requisitos, "estado": r.estado, "motivo": r.motivo,
            "ms": round(r.ms), "avisos": r.avisos, "adjuntos": [ruta for _, ruta in r.adjuntos],
            "pasos": [{"texto": p.texto, "estado": p.estado, "detalle": p.detalle} for p in r.pasos],
            "peticiones": r.peticiones,
        } for r in resultados],
        "hallazgos": [h.__dict__ for h in ctx.hallazgos],
        "cobertura_contrato": cob,
        "limpieza": ctx.resultados_limpieza,
    }
    ruta_json = carpeta / "resultados.json"
    ruta_json.write_text(json.dumps(datos_json, ensure_ascii=False, indent=1), encoding="utf-8")

    # ------------------------------------------------------------------ HTML
    total = len(resultados) or 1
    barra = "".join(f'<div style="width:{cuenta.get(s, 0) * 100 / total:.2f}%;background:{COLORES[s]}" '
                    f'title="{TEXTO_ESTADO[s]}: {cuenta.get(s, 0)}"></div>' for s in [OK, AVISO, FALLO, ERROR, SALTADO])
    tarjetas = "".join(f'<div class="tar" style="border-color:{COLORES[s]}"><div class="num" '
                       f'style="color:{COLORES[s]}">{cuenta.get(s, 0)}</div>{TEXTO_ESTADO[s]}</div>'
                       for s in [OK, AVISO, FALLO, ERROR, SALTADO])
    filas_sec = []
    for sec, rs in por_seccion.items():
        c = Counter(r.estado for r in rs)
        filas_sec.append(f'<tr><td><a href="#sec-{e(sec)}">{e(sec)}</a></td>' +
                         "".join(f'<td style="color:{COLORES[s]}">{c.get(s, 0) or ""}</td>'
                                 for s in [OK, AVISO, FALLO, ERROR, SALTADO]) + "</tr>")
    lista_problemas = "".join(
        f'<li>{_insignia(r.estado)} <a href="#{_ancla(r.escenario.id)}"><b>{e(r.escenario.id)}</b> '
        f'{e(r.escenario.titulo)}</a> <span class="req">{e(" ".join(r.escenario.requisitos))}</span>'
        f'<div class="det">{e(r.motivo)}</div></li>' for r in problemas) or "<li>Ninguno.</li>"
    lista_hallazgos = "".join(
        f'<li><b>[{e(h.gravedad)}]</b> <a href="#{_ancla(h.escenario)}">{e(h.escenario)}</a> · {e(h.texto)} '
        f'<span class="req">{e(" ".join(h.requisitos))}</span></li>' for h in ctx.hallazgos) or "<li>Ninguno.</li>"
    saltados = Counter(r.motivo.split(":")[0] if "módulo" in r.motivo else r.motivo
                       for r in resultados if r.estado == SALTADO)
    lista_saltados = "".join(f"<li>{n} × {e(m)}</li>" for m, n in saltados.most_common()) or "<li>Ninguno.</li>"
    secciones = "".join(f'<h3 id="sec-{e(sec)}">{e(sec)}</h3>' + "".join(_bloque_escenario(r) for r in rs)
                        for sec, rs in por_seccion.items())
    filas_req = "".join(
        f'<tr><td class="req">{e(q)}</td><td>{_insignia(_peor([r.estado for r in rs]))}</td><td>' +
        ", ".join(f'<a href="#{_ancla(r.escenario.id)}" style="color:{COLORES[r.estado]}">{e(r.escenario.id)}</a>'
                  for r in rs) + "</td></tr>"
        for q, rs in sorted(por_requisito.items(), key=lambda x: (x[0].split("-")[0], int(re.sub(r"\D", "", x[0]) or 0))))
    pct = 100 * len(cob["usadas"]) / cob["total"] if cob["total"] else 0
    sin_usar = "".join(f"<li><code>{e(x)}</code></li>" for x in cob["sin_usar"])
    filas_lentas = "".join(
        f'<tr class="{"aviso" if p.ms > UMBRAL_LENTO_MS else ""}"><td>{p.ms:.0f}</td><td>{e(p.metodo)}</td>'
        f'<td class="ruta">{e(p.ruta)}</td><td>{p.estado}</td><td>{e(p.quien)}</td></tr>' for p in lentas)
    filas_5xx = "".join(f'<tr class="mal"><td>{e(p.metodo)}</td><td class="ruta">{e(p.ruta)}</td><td>{p.estado}</td>'
                        f'<td class="rid">{e(p.request_id)}</td><td><pre>{e(p.texto[:600])}</pre></td></tr>'
                        for p in errores_5xx) or '<tr><td colspan="5">Ninguno.</td></tr>'
    filas_limpieza = "".join(
        f'<tr class="{"" if x["ok"] else "aviso"}"><td>{e(x["escenario"])}</td><td>{e(x["que"])}</td>'
        f'<td>{"sí" if x["ok"] else "NO"}</td><td>{e(x["detalle"])}</td></tr>' for x in ctx.resultados_limpieza) \
        or '<tr><td colspan="4">No había nada que limpiar.</td></tr>'
    tiempos = [p.ms for p in ctx.todas_peticiones]
    mediana = sorted(tiempos)[len(tiempos) // 2] if tiempos else 0
    info_filas = "".join(f"<tr><th>{e(k)}</th><td>{e(str(v))}</td></tr>" for k, v in info.items())

    pagina = f"""<!doctype html><html lang="es"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>amaSón · Informe de pruebas de extremo a extremo · {e(info.get("Inicio", ""))}</title>
<style>
body{{font:14px/1.45 system-ui,Segoe UI,Arial,sans-serif;margin:0;color:#1d1d1f;background:#f6f6f4}}
main{{max-width:1180px;margin:auto;padding:24px}}
h1{{font-size:24px;margin:0 0 4px}} h2{{margin-top:36px;border-bottom:2px solid #ddd;padding-bottom:4px}}
h3{{margin-top:26px;color:#333}}
.sub{{color:#555;margin:0 0 16px}}
table{{border-collapse:collapse;width:100%;background:#fff;margin:8px 0}}
th,td{{border:1px solid #e2e2e2;padding:4px 7px;text-align:left;vertical-align:top}}
th{{background:#f0f0ee}}
.tars{{display:flex;gap:10px;flex-wrap:wrap;margin:14px 0}}
.tar{{background:#fff;border-left:5px solid;padding:8px 14px;min-width:120px}}
.num{{font-size:26px;font-weight:700}}
.barra{{display:flex;height:14px;border-radius:7px;overflow:hidden;background:#ddd}}
.ins{{color:#fff;border-radius:4px;padding:1px 7px;font-size:12px;white-space:nowrap}}
.req{{font-family:ui-monospace,Consolas,monospace;font-size:12px;color:#36518a}}
details.esc{{background:#fff;border:1px solid #e2e2e2;border-radius:6px;margin:6px 0;padding:6px 10px}}
details.esc>summary{{cursor:pointer}}
.cuerpo-esc{{padding:6px 4px}}
.motivo{{background:#fff4f2;border-left:4px solid #b3261e;padding:6px 10px}}
.det{{color:#444;font-size:13px;white-space:pre-wrap}}
.adjuntos{{display:flex;flex-wrap:wrap;gap:8px}} .adjuntos figure{{margin:0;width:240px}}
.adjuntos img{{width:240px;border:1px solid #ccc}} .adjuntos figcaption{{font-size:12px}}
.pasos{{margin:4px 0 8px 0}} .pt{{font-size:12px}}
.pet td,.pet th{{font-size:12px}} .ruta{{font-family:ui-monospace,Consolas,monospace}}
.rid{{font-family:ui-monospace,Consolas,monospace;font-size:11px;color:#777}}
tr.mal td{{background:#fbe9e7}} tr.aviso td{{background:#fff8e1}}
pre{{white-space:pre-wrap;word-break:break-all;background:#f7f7f7;padding:6px;margin:3px 0;font-size:12px}}
.cuerpos b{{font-size:12px}}
ul.cols{{columns:2;font-size:12px}}
.nota{{background:#eef3fb;border-left:4px solid #36518a;padding:8px 12px}}
@media print{{details{{display:block}} details>summary{{list-style:none}}}}
</style></head><body><main>
<h1>amaSón · Informe de pruebas de extremo a extremo</h1>
<p class="sub">Batería <code>pruebas/e2e</code> · requisitos de referencia <b>v0.4</b> · datos ficticios (RF-06)</p>
<table>{info_filas}</table>
<div class="tars">{tarjetas}</div>
<div class="barra">{barra}</div>

<h2>1. Qué hay que corregir primero</h2>
<p>Errores (el servidor respondió 5xx, no contestó o falló la propia batería) y fallos (no hace lo
que dicen los requisitos). Cada uno enlaza a su detalle con las peticiones y los cuerpos.
El fichero <code>fallos.md</code> de esta misma carpeta trae lo mismo con un prompt para pedir la corrección.</p>
<ol>{lista_problemas}</ol>

<h2>2. Hallazgos para revisar</h2>
<p>No paran ninguna prueba, pero muestran huecos frente a los requisitos o puntos provisionales.</p>
<ul>{lista_hallazgos}</ul>

<h2>3. Resumen por sección</h2>
<table><tr><th>Sección</th><th>Correctos</th><th>Con avisos</th><th>Fallos</th><th>Errores</th><th>Saltados</th></tr>
{"".join(filas_sec)}</table>
<p><b>Saltados, por motivo</b></p><ul>{lista_saltados}</ul>

<h2>4. Detalle de los escenarios</h2>
{secciones}

<h2>5. Cobertura de requisitos</h2>
<p>Cada requisito con el peor resultado de los escenarios que lo comprueban.</p>
<table><tr><th>Requisito</th><th>Resultado</th><th>Escenarios</th></tr>{filas_req}</table>

<h2>6. Cobertura del contrato de la API</h2>
<p>Operaciones de <code>backend/openapi/openapi.json</code> que la batería ha llamado al menos una vez:
<b>{len(cob["usadas"])} de {cob["total"]} ({pct:.0f} %)</b>.</p>
<details><summary>Operaciones sin probar ({len(cob["sin_usar"])})</summary><ul class="cols">{sin_usar}</ul></details>

<h2>7. Tiempos de respuesta</h2>
<p>{len(tiempos)} peticiones · mediana {mediana:.0f} ms · en amarillo las de más de {UMBRAL_LENTO_MS} ms
(RNF-03 no fija una cifra: solo se mide).</p>
<table><tr><th>ms</th><th>Método</th><th>Ruta</th><th>Código</th><th>Quién</th></tr>{filas_lentas}</table>

<h2>8. Respuestas 5xx del servidor</h2>
<table><tr><th>Método</th><th>Ruta</th><th>Código</th><th>x-request-id</th><th>Cuerpo</th></tr>{filas_5xx}</table>
<p class="nota">Con el <code>x-request-id</code> se encuentra la línea exacta en el registro del servidor.</p>

<h2>9. Limpieza de los datos de prueba</h2>
<p>Lo creado lleva el prefijo <code>{e(ctx.prefijo)}</code>. Las filas en amarillo no se pudieron
borrar o dar de baja por la API y quedan en la base de datos.</p>
<table><tr><th>Escenario</th><th>Qué</th><th>¿Hecho?</th><th>Detalle</th></tr>{filas_limpieza}</table>
</main></body></html>"""
    ruta_html = carpeta / "informe.html"
    ruta_html.write_text(pagina, encoding="utf-8")

    # ------------------------------------------------------------------ fallos.md
    lineas = [f"# Fallos de la batería de extremo a extremo · {info.get('Inicio', '')}", "",
              f"Servidor `{info.get('Servidor', '')}` · versión {info.get('Versión del servidor', '?')} · "
              f"commit de la batería {info.get('Commit de la batería', '?')}", "",
              f"Resumen: {', '.join(f'{TEXTO_ESTADO[s]}: {cuenta.get(s, 0)}' for s in ORDEN_ESTADOS)}.", ""]
    if problemas:
        lineas += ["## Prompt para corregirlos", "",
                   "> Lee `CLAUDE.md` y `docs/requisitos/requisitos.md` (v0.4). La batería de extremo a extremo "
                   "(`pruebas/e2e`) ha encontrado los defectos de abajo. Para cada uno: reprodúcelo, busca la "
                   "causa en el módulo afectado, corrígelo sin cambiar el significado de ningún requisito y "
                   "añade o ajusta la prueba `*_real.rs` del módulo que lo demuestre. Si el fallo es de la "
                   "batería y no del sistema (la batería espera algo que los requisitos no dicen), corrige "
                   "la batería y explícalo. Si depende de un PI abierto, no inventes la respuesta: márcalo "
                   "[PROVISIONAL] con su PI y avísame. Cita los IDs en el commit y en la PR. Al terminar, "
                   "vuelve a lanzar solo esos escenarios con `python pruebas/e2e/ejecutar.py --solo <ID> ...`.",
                   ""]
        for r in problemas:
            es = r.escenario
            lineas += [f"## {es.id} · {es.titulo} ({TEXTO_ESTADO[r.estado]})", "",
                       f"- Sección: {es.seccion} · requisitos: {', '.join(es.requisitos) or '—'}",
                       f"- Motivo: {r.motivo}"]
            fallido = next((p for p in r.pasos if p.estado != OK), None)
            if fallido:
                lineas.append(f"- Paso: {fallido.texto}")
            lineas += ["", "Últimas peticiones:", "", "```"]
            for p in r.peticiones[-4:]:
                lineas.append(f"{p['metodo']} {p['ruta']} → {p['estado']} ({p['ms']} ms, x-request-id "
                              f"{p.get('request_id') or '-'}, {p.get('quien') or ''})")
                if p.get("enviado"):
                    lineas.append(f"  enviado: {p['enviado'][:800]}")
                if p.get("recibido"):
                    lineas.append(f"  recibido: {p['recibido'][:800]}")
            lineas += ["```", ""]
            if r.traza:
                lineas += ["```", r.traza.strip()[-1500:], "```", ""]
    else:
        lineas += ["Sin fallos ni errores.", ""]
    if ctx.hallazgos:
        lineas += ["## Hallazgos para revisar", ""]
        lineas += [f"- [{h.gravedad}] {h.escenario}: {h.texto} {' '.join(h.requisitos)}" for h in ctx.hallazgos]
        lineas.append("")
    pendientes = [x for x in ctx.resultados_limpieza if not x["ok"]]
    if pendientes:
        lineas += ["## Datos de prueba que no se pudieron limpiar", ""]
        lineas += [f"- {x['escenario']}: {x['que']} · {x['detalle']}" for x in pendientes]
    ruta_md = carpeta / "fallos.md"
    ruta_md.write_text("\n".join(lineas) + "\n", encoding="utf-8")
    return {"html": ruta_html, "json": ruta_json, "md": ruta_md}


def fecha_hora() -> str:
    return dt.datetime.now().strftime("%d/%m/%Y %H:%M:%S")
