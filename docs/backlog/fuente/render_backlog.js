// Uso: node render_backlog.js <dir> <version>  -> genera _portada.pdf y _cuerpo.pdf en <dir>
const path = require('path');
const dir = process.argv[2], ver = process.argv[3];
(async () => {
  const { chromium } = require('playwright');
  const b = await chromium.launch(); const p = await b.newPage();
  await p.goto('file://' + path.join(dir, 'portada.html'));
  await p.pdf({ path: path.join(dir, '_portada.pdf'), format: 'A4', printBackground: true, preferCSSPageSize: true });
  await p.goto('file://' + path.join(dir, 'backlog.html'));
  const st = 'font-family:Inter,sans-serif;font-size:7pt;color:#6B7280;width:100%;padding:0 20mm;display:flex;justify-content:space-between;';
  await p.pdf({ path: path.join(dir, '_cuerpo.pdf'), format: 'A4', printBackground: true, preferCSSPageSize: true, displayHeaderFooter: true,
    headerTemplate: `<div style="${st}padding-top:9mm;"><span style="border-bottom:0.5pt solid #CBD2DC;width:100%;display:flex;justify-content:space-between;padding-bottom:3pt"><span><b style="color:#111A2E">amaSón</b> · Product Backlog</span><span>AMS-PB · v${ver}</span></span></div>`,
    footerTemplate: `<div style="${st}padding-bottom:8mm;"><span></span><span>Página <span class="pageNumber"></span> de <span class="totalPages"></span></span></div>` });
  await b.close();
})();
