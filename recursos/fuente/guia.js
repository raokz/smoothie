const { chromium } = require('playwright'), path = require('path');
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 2 });
  await p.goto('file://' + path.resolve('guia.html'));
  const e = await p.$$('.p');
  await e[0].screenshot({ path: '../kit/smoothie-en-uso.png' });
  await e[1].screenshot({ path: '../kit/smoothie-guia-de-uso.png' });
  await p.pdf({ path: '../kit/smoothie-guia.pdf', width: '1600px', height: '1000px', printBackground: true });
  await b.close();
})();
