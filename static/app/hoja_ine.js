// Copia de una credencial (INE) en hoja carta: endereza la foto por sus 4 esquinas y arma el PDF con
// los dos lados a tamaño real. Todo en el celular, sin servidor y sin librerías. No sabe nada de
// pantallas: la de la app es ine.js, y puede usarlo cualquier otra.
const HojaIne = (() => {
    const CARTA = { w: 215.9, h: 279.4 };             // mm
    const TARJETA = { w: 85.6, h: 53.98, radio: 3.2 }; // mm, tamaño ID-1 (INE, licencia, bancarias)
    const ARRIBA = 35, SEPARACION = 15;               // mm
    const DPI = 400;                                  // más que los 300 de las fotos: hay letra muy chica
    const px = (mm) => Math.round((mm / 25.4) * DPI);

    /** Dónde va cada lado en la hoja, en mm desde la esquina de arriba a la izquierda. */
    const LUGARES = [0, 1].map((i) => ({
        x: (CARTA.w - TARJETA.w) / 2,
        y: ARRIBA + i * (TARJETA.h + SEPARACION),
        w: TARJETA.w,
        h: TARJETA.h,
    }));

    function lienzo(w, h) {
        const c = document.createElement('canvas');
        c.width = w;
        c.height = h;
        return c;
    }

    /** ¿Las 4 esquinas, en orden, forman una figura sin cruces ni picos hacia adentro? */
    function esquinasValidas(p) {
        return p.every((a, i) => {
            const b = p[(i + 1) % 4], c = p[(i + 2) % 4];
            return (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x) > 1;
        });
    }

    /**
     * La credencial de frente. `esquinas`: [arriba izq, arriba der, abajo der, abajo izq] en px de
     * `fuente` (un canvas). Para cada punto de la tarjeta derecha se busca de qué punto de la foto
     * viene (transformación de perspectiva) y se promedian sus 4 vecinos.
     */
    function enderezar(fuente, esquinas) {
        const [p0, p1, p2, p3] = esquinas;
        const dx1 = p1.x - p2.x, dx2 = p3.x - p2.x, sx = p0.x - p1.x + p2.x - p3.x;
        const dy1 = p1.y - p2.y, dy2 = p3.y - p2.y, sy = p0.y - p1.y + p2.y - p3.y;
        const det = dx1 * dy2 - dx2 * dy1;
        const g = (sx * dy2 - dx2 * sy) / det, h = (dx1 * sy - sx * dy1) / det;
        const a = p1.x - p0.x + g * p1.x, b = p3.x - p0.x + h * p3.x;
        const d = p1.y - p0.y + g * p1.y, e = p3.y - p0.y + h * p3.y;

        const W = px(TARJETA.w), H = px(TARJETA.h);
        const fw = fuente.width, fh = fuente.height;
        const de = fuente.getContext('2d').getImageData(0, 0, fw, fh).data;
        const sale = lienzo(W, H);
        const ctx = sale.getContext('2d');
        const imagen = ctx.createImageData(W, H);
        const salida = imagen.data;
        for (let j = 0, o = 0; j < H; j++) {
            const v = (j + .5) / H;
            for (let i = 0; i < W; i++, o += 4) {
                const u = (i + .5) / W;
                const w = g * u + h * v + 1;
                const x = Math.min(fw - 1.001, Math.max(0, (a * u + b * v + p0.x) / w - .5));
                const y = Math.min(fh - 1.001, Math.max(0, (d * u + e * v + p0.y) / w - .5));
                const x0 = x | 0, y0 = y | 0, rx = x - x0, ry = y - y0;
                const k = (y0 * fw + x0) * 4, k2 = k + fw * 4;
                for (let c = 0; c < 3; c++) {
                    salida[o + c] = (de[k + c] * (1 - rx) + de[k + 4 + c] * rx) * (1 - ry)
                              + (de[k2 + c] * (1 - rx) + de[k2 + 4 + c] * rx) * ry;
                }
                salida[o + 3] = 255;
            }
        }
        ctx.putImageData(imagen, 0, 0);
        return sale;
    }

    /** Copia lista para la hoja: en grises si es b/n, y en blanco lo que asoma tras las esquinas redondas. */
    function acabado(recta, bn) {
        const W = recta.width, H = recta.height, r = px(TARJETA.radio);
        const sale = lienzo(W, H);
        const ctx = sale.getContext('2d');
        ctx.drawImage(recta, 0, 0);
        if (bn) {
            const imagen = ctx.getImageData(0, 0, W, H);
            const p = imagen.data;
            const cuantos = new Uint32Array(256);
            for (let i = 0; i < p.length; i += 4) {
                p[i] = p[i] * .299 + p[i + 1] * .587 + p[i + 2] * .114;
                cuantos[p[i]]++;
            }
            // El 1 % más oscuro a negro y el 1 % más claro a blanco: una foto con poca luz no sale gris.
            const tope = (W * H) / 100;
            let negro = 0, blanco = 255;
            for (let n = cuantos[0]; n < tope && negro < 254; n += cuantos[++negro]);
            for (let n = cuantos[255]; n < tope && blanco > negro + 1; n += cuantos[--blanco]);
            for (let i = 0; i < p.length; i += 4) {
                p[i] = p[i + 1] = p[i + 2] = ((p[i] - negro) * 255) / (blanco - negro);
            }
            ctx.putImageData(imagen, 0, 0);
        }
        ctx.globalCompositeOperation = 'destination-in';
        ctx.beginPath();
        ctx.moveTo(r, 0);
        ctx.arcTo(W, 0, W, H, r);
        ctx.arcTo(W, H, 0, H, r);
        ctx.arcTo(0, H, 0, 0, r);
        ctx.arcTo(0, 0, W, 0, r);
        ctx.fill();
        ctx.globalCompositeOperation = 'destination-over';
        ctx.fillStyle = '#fff';
        ctx.fillRect(0, 0, W, H);
        return sale;
    }

    const aJpeg = (c) => new Promise((ok, mal) =>
        c.toBlob((b) => (b ? ok(b) : mal(new Error('sin imagen'))), 'image/jpeg', .9));

    /**
     * PDF de una hoja carta con los lados (JPEG) en sus `LUGARES`. Un PDF así es corto: 4 objetos de
     * texto y cada JPEG tal cual (`DCTDecode`), por eso no hace falta una librería.
     */
    async function pdf(jpegs) {
        const pt = (mm) => ((mm * 72) / 25.4).toFixed(2);
        const W = px(TARJETA.w), H = px(TARJETA.h);
        const datos = await Promise.all(jpegs.map(async (b) => new Uint8Array(await b.arrayBuffer())));
        const dibujo = jpegs.map((_, i) => {
            const l = LUGARES[i];
            return `q ${pt(l.w)} 0 0 ${pt(l.h)} ${pt(l.x)} ${pt(CARTA.h - l.y - l.h)} cm /L${i} Do Q`;
        }).join('\n');
        const objetos = [
            // PrintScaling None: los visores proponen imprimir a tamaño real, sin ajustar a la hoja.
            ['<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /PrintScaling /None >> >>'],
            ['<< /Type /Pages /Kids [3 0 R] /Count 1 >>'],
            [`<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${pt(CARTA.w)} ${pt(CARTA.h)}] /Contents 4 0 R `
                + `/Resources << /XObject << ${datos.map((_, i) => `/L${i} ${5 + i} 0 R`).join(' ')} >> >> >>`],
            [`<< /Length ${dibujo.length} >>\nstream\n${dibujo}\nendstream`],
            ...datos.map((d) => [
                `<< /Type /XObject /Subtype /Image /Width ${W} /Height ${H} /ColorSpace /DeviceRGB `
                    + `/BitsPerComponent 8 /Filter /DCTDecode /Length ${d.length} >>\nstream\n`,
                d, '\nendstream']),
        ];
        const partes = ['%PDF-1.4\n'];
        let largo = partes[0].length;
        const agrega = (p) => { partes.push(p); largo += p.length; };   // todo el texto es ASCII
        const donde = objetos.map((o, i) => {
            const inicio = largo;
            agrega(`${i + 1} 0 obj\n`);
            o.forEach(agrega);
            agrega('\nendobj\n');
            return inicio;
        });
        const xref = largo;
        agrega(`xref\n0 ${objetos.length + 1}\n0000000000 65535 f \n`
            + donde.map((n) => `${String(n).padStart(10, '0')} 00000 n \n`).join('')
            + `trailer\n<< /Size ${objetos.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`);
        return new Blob(partes, { type: 'application/pdf' });
    }

    return { CARTA, TARJETA, LUGARES, lienzo, esquinasValidas, enderezar, acabado, aJpeg, pdf };
})();
