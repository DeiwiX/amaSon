const fs = require('fs');
const path = require('path');
const dir = __dirname;
(async () => {
  const mode = process.argv[2];
  if (mode === 'svg') {
    const { instance } = require('@viz-js/viz');
    const viz = await instance();
    fs.mkdirSync(path.join(dir, 'svg'), { recursive: true });
    for (const f of fs.readdirSync(path.join(dir, 'dot'))) {
      const src = fs.readFileSync(path.join(dir, 'dot', f), 'utf8');
      const svg = viz.renderString(src, { format: 'svg', engine: 'dot' });
      fs.writeFileSync(path.join(dir, 'svg', f.replace('.dot', '.svg')), svg);
    }
  } else {
    const { chromium } = require('playwright');
    const b = await chromium.launch();
    const p = await b.newPage();
    await p.goto('file://' + path.join(dir, process.argv[4]||'spec.html'));
    await p.pdf({ path: process.argv[3], format: 'A4', printBackground: true, preferCSSPageSize: true,
      displayHeaderFooter: true, headerTemplate: '<span></span>',
      footerTemplate: '<div style="font-size:7pt;width:100%;text-align:center;color:#64748b;font-family:Inter">amaSón · '+(process.argv[5]||'Especificación del modelo de datos v0.1')+' · <span class="pageNumber"></span>/<span class="totalPages"></span></div>' });
    await b.close();
  }
})();
