// Uso: node render.js svg   |   node render.js pdf <salida.pdf> <version>
const fs = require('fs'), path = require('path');
const { execFileSync } = require('child_process');
const dir = path.join(__dirname, 'doc');
(async () => {
  if (process.argv[2] === 'svg') {
    const { instance } = require('@viz-js/viz');
    const viz = await instance();
    fs.mkdirSync(path.join(dir, 'svg'), { recursive: true });
    for (const f of fs.readdirSync(path.join(dir, 'dot'))) {
      const svg = viz.renderString(fs.readFileSync(path.join(dir, 'dot', f), 'utf8'), { format: 'svg', engine: 'dot' });
      fs.writeFileSync(path.join(dir, 'svg', f.replace('.dot', '.svg')), svg);
    }
    return;
  }
  const out = process.argv[3], ver = process.argv[4] || '1.0';
  const { chromium } = require('playwright');
  const b = await chromium.launch(); const p = await b.newPage();
  await p.goto('file://' + path.join(dir, 'portada.html'));
  await p.pdf({ path: path.join(dir, '_portada.pdf'), format: 'A4', printBackground: true, preferCSSPageSize: true });
  await p.goto('file://' + path.join(dir, 'modelo.html'));
  const st = 'font-family:Inter,sans-serif;font-size:7pt;color:#6B7280;width:100%;padding:0 20mm;display:flex;justify-content:space-between;';
  await p.pdf({ path: path.join(dir, '_cuerpo.pdf'), format: 'A4', printBackground: true, preferCSSPageSize: true, displayHeaderFooter: true,
    headerTemplate: `<div style="${st}padding-top:9mm;"><span style="border-bottom:0.5pt solid #CBD2DC;width:100%;display:flex;justify-content:space-between;padding-bottom:3pt"><span><b style="color:#111A2E">amaSón</b> · Modelo de datos de referencia</span><span>AMS-BD-MOD · v${ver}</span></span></div>`,
    footerTemplate: `<div style="${st}padding-bottom:8mm;"><span></span><span>Página <span class="pageNumber"></span> de <span class="totalPages"></span></span></div>` });
  await b.close();
  execFileSync('python3', ['-c', 'import pypdf,sys\nw=pypdf.PdfWriter()\nfor f in sys.argv[1:3]: w.append(f)\nw.write(sys.argv[3])',
    path.join(dir, '_portada.pdf'), path.join(dir, '_cuerpo.pdf'), out]);
})();
